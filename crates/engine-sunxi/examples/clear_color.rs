//! The `clear-color` example as a program for the stick: the smallest thing
//! that shows the display path works.

fn main() -> anyhow::Result<()> {
    engine_sunxi::run::<clear_color::ClearColor>()
}
