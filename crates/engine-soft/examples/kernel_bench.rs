//! Times the renderer's row loops one at a time, at each set of vector
//! instructions this processor has, beside the same work a pixel at a time:
//! run it on the machine you want numbers for.
//!
//!     cargo run --release -p engine-soft --example kernel_bench [pixels a row]
//!
//! Nanoseconds a pixel, the best of five runs. "pixel" is the single-pixel
//! function called in a loop, which is what the row loops must match byte
//! for byte and roughly what a loop costs when the compiler does not
//! vectorise it. A level that is no faster than "pixel" is a loop to look at
//! in the disassembly. With no argument it times rows of 640 pixels, which
//! stay in the cache as a band does, and rows of 8, where the call and the
//! pixels after the last block are most of the cost.

fn main() {
    let widths: Vec<usize> = match std::env::args().nth(1).and_then(|arg| arg.parse().ok()) {
        Some(pixels) => vec![pixels],
        None => vec![640, 8],
    };
    println!("{}", std::env::consts::ARCH);
    for pixels in widths {
        // About four million pixels a measurement.
        let rows = (4_000_000 / pixels.max(1)).max(1);
        let lines = engine_soft::kernel_bench::run(pixels, rows);
        println!("\nrows of {pixels} pixels, nanoseconds a pixel");
        let mut kernel = "";
        for line in &lines {
            if line.kernel != kernel {
                kernel = line.kernel;
                print!("\n{kernel:<24}");
            }
            print!("  {} {:>6.2}", line.level, line.nanoseconds_a_pixel);
        }
        println!();
    }
}
