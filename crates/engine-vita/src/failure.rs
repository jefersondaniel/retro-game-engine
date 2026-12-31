//! Telling the player why the game stopped.
//!
//! A console has no terminal, so an error that ends the game is shown on the
//! screen until a button is pressed, as LÖVE does. The same text then goes to
//! `ERROR_FILE` on the memory card and to the log.
//!
//! The renderer need not work for this, and nothing up to the picture on the screen
//! takes memory from the heap. The text is
//! built in a buffer of its own, the letters are bits in the program (`font.rs`), and the
//! CPU draws them into a plain frame buffer. That is contiguous main memory, which nothing
//! else here takes, so a game cannot have filled it; video memory is tried if the
//! display refuses it. The system's own message dialog was no choice: it needs GXM
//! running and drawing under it.
//!
//! It is for an error the game returned and for a panic on its thread, once either has
//! ended the session. A panic on another thread is only logged, as on the other hosts:
//! the engine catches a worker's or a decoder's, and the game goes on. A program the C
//! library or the system ends says nothing here, and an allocation the heap has no room
//! for is one of those.
//!
//! What only computes is also built for tests on any machine.

mod font;

use std::ffi::CStr;
use std::fmt;

const WIDTH: usize = 960;
const HEIGHT: usize = 544;
/// Screen pixels to a pixel of the font.
const SCALE: usize = 2;
const MARGIN: usize = 32;
const ROW_STEP: usize = (font::ROWS + 4) * SCALE;
/// Rows of text the screen has room for between its margins.
const SCREEN_ROWS: usize = (HEIGHT - 2 * MARGIN) / ROW_STEP;

// Alpha, blue, green, red.
const PAPER: u32 = 0xFF38_2018;
const INK: u32 = 0xFFFF_FFFF;

/// Holds the last error of any game made with the engine, so it does not grow.
const ERROR_FILE: &str = "ux0:data/rge/last-error.txt";
const FOOTER: [&str; 2] = [
    "This text is also in ux0:data/rge/last-error.txt",
    "Press any button to close the game.",
];
/// How long buttons do nothing: two seconds of a 60 Hz screen.
#[cfg(target_os = "vita")]
const UNREAD_FRAMES: u32 = 120;

/// A message in memory of its own. What does not fit is left out, and the last byte
/// stays 0 so that C can read it.
struct Text {
    bytes: [u8; 2048],
    length: usize,
}

impl Text {
    const fn new() -> Self {
        Self {
            bytes: [0; 2048],
            length: 0,
        }
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.length]).unwrap_or_default()
    }

    #[cfg_attr(not(target_os = "vita"), allow(dead_code))]
    fn as_c_str(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.bytes).unwrap_or_default()
    }
}

impl fmt::Write for Text {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut fits = text.len().min(self.bytes.len() - 1 - self.length);
        while !text.is_char_boundary(fits) {
            fits -= 1;
        }
        self.bytes[self.length..][..fits].copy_from_slice(&text.as_bytes()[..fits]);
        self.length += fits;
        Ok(())
    }
}

/// What the message is about.
struct Game<'a> {
    title: &'a str,
    /// The folder the player put the game's files in, if they did.
    folder: Option<&'a str>,
}

/// The message for `causes`, from what happened to why.
fn message<C: fmt::Display>(game: &Game<'_>, causes: impl IntoIterator<Item = C>) -> Text {
    use fmt::Write;
    let mut text = Text::new();
    // Writing to a `Text` never fails.
    let _ = writeln!(text, "{}\n", game.title);
    for cause in causes {
        let _ = writeln!(text, "{cause}");
    }
    // An error about the folder itself has said it.
    if let Some(folder) = game.folder.filter(|folder| !text.as_str().contains(folder)) {
        let _ = writeln!(text, "\nThe game's files are read from {folder}");
    }
    text
}

fn glyph(letter: char) -> &'static [u8; 1 + font::ROWS] {
    let index = |letter: u8| usize::from(letter.wrapping_sub(font::FIRST));
    u8::try_from(letter)
        .ok()
        .and_then(|letter| font::GLYPHS.get(index(letter)))
        .unwrap_or(&font::GLYPHS[index(b'?')])
}

/// Split `text` after what fits in a row, at a space where there is one.
fn first_row(text: &str) -> (&str, &str) {
    let mut room = (WIDTH - 2 * MARGIN) / SCALE;
    let mut space = None;
    for (at, letter) in text.char_indices() {
        if letter == '\n' {
            return (&text[..at], &text[at + 1..]);
        }
        let advance = usize::from(glyph(letter)[0]);
        if advance > room {
            return match space {
                Some(space) => (&text[..space], &text[space + 1..]),
                None => text.split_at(at),
            };
        }
        if letter == ' ' {
            space = Some(at);
        }
        room -= advance;
    }
    (text, "")
}

/// Draw one row of text. `screen` is `WIDTH` by `HEIGHT` pixels.
fn draw_row(row: &str, top: usize, screen: &mut [u32]) {
    let mut left = MARGIN;
    for letter in row.chars() {
        let [advance, bits @ ..] = glyph(letter);
        for y in 0..font::ROWS * SCALE {
            for x in 0..8 * SCALE {
                if bits[y / SCALE] >> (x / SCALE) & 1 != 0 {
                    screen[(top + y) * WIDTH + left + x] = INK;
                }
            }
        }
        left += usize::from(*advance) * SCALE;
    }
}

/// Fill the screen with the message, and `FOOTER` in the last rows.
fn draw(mut text: &str, screen: &mut [u32]) {
    screen.fill(PAPER);
    let top = |row| MARGIN + row * ROW_STEP;
    // One row stays empty above the footer.
    let footer = SCREEN_ROWS - FOOTER.len();
    for row in 0..footer - 1 {
        let (line, rest) = first_row(text);
        draw_row(line, top(row), screen);
        text = rest;
    }
    for (row, line) in FOOTER.iter().enumerate() {
        draw_row(line, top(footer + row), screen);
    }
}

#[cfg(target_os = "vita")]
pub(crate) use device::{report, report_panic, set_game, watch_panics};

#[cfg(target_os = "vita")]
mod device {
    use std::ffi::c_void;
    use std::fmt::Write;
    use std::sync::{Mutex, OnceLock, PoisonError};

    use super::{draw, message, Game, Text, ERROR_FILE, HEIGHT, UNREAD_FRAMES, WIDTH};
    use crate::{logging, sys, SAVE_ROOT};

    static GAME: OnceLock<(&'static str, Option<String>)> = OnceLock::new();
    /// The last panic of the game's thread. The hook sees where it was, `catch_unwind`
    /// does not.
    static PANIC: Mutex<Text> = Mutex::new(Text::new());

    /// Name the game for the messages. `folder` is where the player put its files.
    pub(crate) fn set_game(title: &'static str, folder: Option<&str>) {
        let _ = GAME.set((title, folder.map(str::to_owned)));
    }

    fn game() -> Game<'static> {
        let (title, folder) = GAME
            .get()
            .map_or(("", None), |(title, folder)| (*title, folder.as_deref()));
        Game { title, folder }
    }

    /// Show an error the game returned, until a button is pressed.
    pub(crate) fn report(error: &anyhow::Error) {
        show(&message(&game(), error.chain()));
    }

    /// Show the panic that ended the game, until a button is pressed.
    pub(crate) fn report_panic() {
        let text = {
            let panic = PANIC.lock().unwrap_or_else(PoisonError::into_inner);
            let what = ["The game stopped because of a fault in it.", panic.as_str()];
            message(&game(), what)
        };
        show(&text);
    }

    /// Log every panic from here on, and keep the text of one on the calling thread.
    pub(crate) fn watch_panics() {
        let game_thread = std::thread::current().id();
        std::panic::set_hook(Box::new(move |panic| {
            let mut text = Text::new();
            let _ = write!(text, "{panic}");
            logging::print_c(text.as_c_str());
            if std::thread::current().id() == game_thread {
                // The last and not the first: one before it was caught, and the game went on.
                *PANIC.lock().unwrap_or_else(PoisonError::into_inner) = text;
            }
        }));
    }

    fn show(text: &Text) {
        // Main memory first also for Vita3K: at the address of an image the game drew into
        // and freed, it shows that image and not what the CPU wrote.
        let kinds = [sys::MEMORY_MAIN_CONTIGUOUS, sys::MEMORY_VIDEO];
        let shown = kinds.into_iter().any(|kind| show_in(kind, text.as_str()));
        logging::print_c(text.as_c_str());
        // Last, as only this may need the heap.
        if let Err(error) = std::fs::create_dir_all(SAVE_ROOT)
            .and_then(|()| std::fs::write(ERROR_FILE, text.as_str()))
        {
            logging::print(&format!("{ERROR_FILE}: {error}"));
        }
        if !shown {
            return;
        }
        // Someone who is playing presses buttons, and has not read this yet.
        for _ in 0..UNREAD_FRAMES {
            wait_for_the_screen();
        }
        while button_is_down() {
            wait_for_the_screen();
        }
        while !button_is_down() {
            wait_for_the_screen();
        }
    }

    fn wait_for_the_screen() {
        // SAFETY: takes nothing.
        unsafe { sys::sceDisplayWaitVblankStart() };
    }

    fn button_is_down() -> bool {
        let mut data = sys::ControllerData::default();
        // SAFETY: room for the one sample asked for.
        let samples = unsafe { sys::sceCtrlPeekBufferPositive(0, &mut data, 1) };
        samples > 0 && data.buttons & sys::ANY_BUTTON != 0
    }

    /// Draw into new memory of this kind and put that on the screen.
    fn show_in(kind: u32, text: &str) -> bool {
        let Some(base) = block(kind) else {
            return false;
        };
        // SAFETY: `WIDTH * HEIGHT` pixels that nothing else has.
        draw(text, unsafe {
            std::slice::from_raw_parts_mut(base.cast(), WIDTH * HEIGHT)
        });
        let frame = sys::DisplayFrame::whole_screen(base);
        // SAFETY: the block is never freed.
        unsafe { sys::sceDisplaySetFrameBuf(&frame, sys::DISPLAY_AT_NEXT_VBLANK) >= 0 }
    }

    /// Memory the display can read. GXM does not need to know it.
    fn block(kind: u32) -> Option<*mut c_void> {
        // What either kind comes in a multiple of.
        const STEP: usize = 1024 * 1024;
        let mut base = std::ptr::null_mut();
        // SAFETY: the name is a C string, no options are given, and the second call
        // writes one pointer.
        let result = unsafe {
            let block = sys::sceKernelAllocMemBlock(
                c"rge error".as_ptr(),
                kind,
                (WIDTH * HEIGHT * 4).next_multiple_of(STEP) as u32,
                std::ptr::null(),
            );
            if block < 0 {
                return None;
            }
            sys::sceKernelGetMemBlockBase(block, &mut base)
        };
        (result >= 0).then_some(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW_WIDTH: usize = (WIDTH - 2 * MARGIN) / SCALE;

    fn width(row: &str) -> usize {
        row.chars()
            .map(|letter| usize::from(glyph(letter)[0]))
            .sum()
    }

    fn rows(mut text: &str) -> Vec<&str> {
        let mut rows = Vec::new();
        while !text.is_empty() {
            let (row, rest) = first_row(text);
            rows.push(row);
            text = rest;
        }
        rows
    }

    #[test]
    fn a_message_says_what_happened_why_and_where_the_files_belong() {
        let game = Game {
            title: "My Game",
            folder: Some("ux0:data/my-game"),
        };
        let error = anyhow::anyhow!("no file levels/1.txt").context("The game could not start.");
        assert_eq!(
            message(&game, error.chain()).as_str(),
            "My Game\n\nThe game could not start.\nno file levels/1.txt\n\n\
             The game's files are read from ux0:data/my-game\n"
        );
    }

    #[test]
    fn a_folder_the_error_names_is_not_named_again() {
        let game = Game {
            title: "My Game",
            folder: Some("ux0:data/my-game"),
        };
        let text = message(&game, ["missing: ux0:data/my-game"]);
        assert_eq!(text.as_str(), "My Game\n\nmissing: ux0:data/my-game\n");
    }

    #[test]
    fn a_message_too_long_for_its_buffer_is_cut_between_letters() {
        let game = Game {
            title: "a",
            folder: None,
        };
        let text = message(&game, ["é".repeat(5000)]);
        assert_eq!(text.length, text.bytes.len() - 1);
        assert_eq!(text.as_c_str().to_bytes(), text.as_str().as_bytes());
        assert!(text.as_str().trim_end().ends_with('é'));
    }

    #[test]
    fn rows_break_at_spaces_and_fit_the_screen() {
        let words = "the level is missing ".repeat(20);
        let long_path = format!("{}\nlast", "ux0:data/my-game/".repeat(20));
        for text in [words.as_str(), long_path.as_str()] {
            let rows = rows(text);
            assert!(rows.len() > 1);
            assert!(rows
                .iter()
                .all(|row| !row.is_empty() && width(row) <= ROW_WIDTH));
            let kept: String = rows.concat();
            assert_eq!(kept.replace(' ', ""), text.replace([' ', '\n'], ""));
        }
        assert!(rows(&words)[..2]
            .iter()
            .all(|row| row.ends_with(|c: char| c.is_alphabetic())));
    }

    #[test]
    fn a_footer_line_names_the_file_and_fits() {
        assert!(FOOTER[0].ends_with(ERROR_FILE));
        assert!(FOOTER.iter().all(|line| width(line) <= ROW_WIDTH));
    }

    #[test]
    fn any_message_stays_inside_the_screen() {
        let mut screen = vec![0; WIDTH * HEIGHT];
        draw(&"W~é\u{7f}".repeat(2000), &mut screen);
        let inside = |at: usize| {
            let (x, y) = (at % WIDTH, at / WIDTH);
            (MARGIN..WIDTH - MARGIN).contains(&x) && (MARGIN..HEIGHT - MARGIN).contains(&y)
        };
        let ink: Vec<usize> = (0..screen.len()).filter(|at| screen[*at] == INK).collect();
        assert!(!ink.is_empty() && ink.into_iter().all(inside));
    }
}
