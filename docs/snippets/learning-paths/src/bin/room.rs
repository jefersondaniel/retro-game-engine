//! One private, two-player room for the desktop networking tutorial.
//!
//! Assign sides only once both calls arrive. The games frame their own
//! signals, so the server can copy the two byte streams without parsing.

// ANCHOR: room-server
use std::io::{self, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread;

fn pass(mut from: &TcpStream, mut to: &TcpStream) {
    let _ = io::copy(&mut from, &mut to);
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}

fn main() -> io::Result<()> {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:7070".into());
    // ANCHOR: room-pair
    let listener = TcpListener::bind(&address)?;
    println!("Waiting for two players at {address}");
    let (mut first, _) = listener.accept()?;
    println!("One player is here");
    let (mut second, _) = listener.accept()?;
    drop(listener);

    first.write_all(b"O")?;
    second.write_all(b"A")?;
    println!("Both players are here");
    // ANCHOR_END: room-pair

    thread::scope(|scope| {
        scope.spawn(|| pass(&first, &second));
        pass(&second, &first);
    });
    Ok(())
}
// ANCHOR_END: room-server
