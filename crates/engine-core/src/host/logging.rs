//! Host side of game logging through the `log` facade.
//!
//! Games and their libraries log with `engine::log::{error, warn, info,
//! debug, trace}!`. Each host installs one sink at startup that routes
//! records to where that platform shows them: stderr on desktop, logcat on
//! Android, the browser console, the libretro frontend's log. Never the
//! libretro on-screen display; `HostEffect::ReportError` is for that.
//!
//! The `log` facade allows one logger per process, so whichever installs
//! first wins: the host normally, or a game that installs its own before
//! the host starts (for example in `main`).

/// The level hosts enable by default. Games can raise or lower it with
/// `engine::log::set_max_level`.
pub const DEFAULT_LOG_LEVEL: log::LevelFilter = log::LevelFilter::Info;

/// Install `logger` as the process logger at `DEFAULT_LOG_LEVEL`, unless
/// one is already installed; then the existing logger and level stay.
pub fn install_logger(logger: &'static dyn log::Log) {
    // Leaked once per process: a logger lives as long as it does.
    if log::set_logger(Box::leak(Box::new(WithoutPlayers(logger)))).is_ok() {
        log::set_max_level(DEFAULT_LOG_LEVEL);
    }
}

/// Leaves out what the WebRTC libraries log: it has players' network addresses and
/// connection passwords in it, at every level. `rge-net` logs what is safe to show.
struct WithoutPlayers(&'static dyn log::Log);

fn names_players(target: &str) -> bool {
    target == "rtc" || target.starts_with("rtc::") || target.starts_with("rtc_")
}

impl log::Log for WithoutPlayers {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        !names_players(metadata.target()) && self.0.enabled(metadata)
    }

    fn log(&self, record: &log::Record<'_>) {
        if !names_players(record.target()) {
            self.0.log(record);
        }
    }

    fn flush(&self) {
        self.0.flush();
    }
}

/// The line every engine sink writes: `[WARN my_game::parser] message`.
pub fn format_record(record: &log::Record<'_>) -> String {
    format!("[{} {}] {}", record.level(), record.target(), record.args())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_with_players_addresses_do_not_reach_the_sink() {
        struct Sink(std::sync::Mutex<Vec<String>>);
        impl log::Log for Sink {
            fn enabled(&self, _: &log::Metadata<'_>) -> bool {
                true
            }
            fn log(&self, record: &log::Record<'_>) {
                self.0.lock().unwrap().push(record.target().to_owned());
            }
            fn flush(&self) {}
        }
        let sink: &'static Sink = Box::leak(Box::new(Sink(Default::default())));
        let logger = WithoutPlayers(sink);
        for target in [
            "rtc_ice::agent",
            "rtc::peer_connection",
            "engine_net",
            "rtcgame",
        ] {
            let record = log::Record::builder().target(target).build();
            assert_eq!(
                log::Log::enabled(&logger, record.metadata()),
                !names_players(target)
            );
            log::Log::log(&logger, &record);
        }
        assert_eq!(*sink.0.lock().unwrap(), ["engine_net", "rtcgame"]);
    }

    #[test]
    fn records_name_level_and_target() {
        let line = format_record(
            &log::Record::builder()
                .level(log::Level::Warn)
                .target("game::parser")
                .args(format_args!("missing sprite {}", 7))
                .build(),
        );
        assert_eq!(line, "[WARN game::parser] missing sprite 7");
    }
}
