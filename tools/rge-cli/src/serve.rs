//! `--serve`: a local static server for an exported directory (ADR 0103).
//!
//! The browser host reads parts of large files with `Range` requests and
//! probes with `HEAD` (ADR 0048), so the server must answer both honestly:
//! `206` with the exact bytes and `Content-Range`, `416` with
//! `Content-Range: bytes */<size>`, and wasm as `application/wasm`.
//! tower-http's `ServeDir` does, on axum and a single-threaded tokio runtime;
//! the tests below hold it to that. Every response says `Cache-Control:
//! no-cache`, so a rebuilt export is fetched again after a reload.
//!
//! The server binds 127.0.0.1 unless asked otherwise: an export is a
//! development build, not something to expose on a network by default.

use std::net::{SocketAddr, TcpListener};
use std::path::Path;

use anyhow::{Context, Result};
use axum::http::{header, HeaderValue};
use axum::middleware::map_response;
use axum::response::Response;
use axum::Router;
use tower_http::services::ServeDir;

/// Binds `host:port`.
pub(crate) fn bind(host: &str, port: u16) -> Result<TcpListener> {
    TcpListener::bind((host, port)).with_context(|| {
        format!("listening on {host}:{port} (choose another with --port or --host)")
    })
}

/// The URL a browser opens for `address`.
pub(crate) fn url(address: SocketAddr) -> String {
    match address {
        SocketAddr::V4(v4) => format!("http://{}:{}/", v4.ip(), v4.port()),
        SocketAddr::V6(v6) => format!("http://[{}]:{}/", v6.ip(), v6.port()),
    }
}

/// Serves `dir` on `listener` until the process is stopped.
pub(crate) fn run(listener: TcpListener, dir: &Path) -> Result<()> {
    listener
        .set_nonblocking(true)
        .context("configuring the listener")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .context("starting the server runtime")?;
    let router = router(dir);
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::from_std(listener).context("using the listener")?;
        axum::serve(listener, router).await.context("serving")
    })
}

fn router(dir: &Path) -> Router {
    Router::new()
        .fallback_service(ServeDir::new(dir))
        .layer(map_response(no_cache))
}

async fn no_cache(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    use super::*;
    use crate::test_dir::TestDir;

    /// A served directory and its address; the server thread ends with the
    /// test process.
    fn start(dir: &Path) -> SocketAddr {
        let listener = bind("127.0.0.1", 0).unwrap();
        let address = listener.local_addr().unwrap();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || run(listener, &dir));
        address
    }

    /// The status line, headers (lowercase names) and body of one request.
    fn request(
        address: SocketAddr,
        method: &str,
        path: &str,
        extra: &str,
    ) -> (String, Vec<(String, String)>, Vec<u8>) {
        let mut stream = TcpStream::connect(address).unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{extra}\r\n"
        )
        .unwrap();
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).unwrap();
        let split = reply
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("a header block");
        let head = String::from_utf8(reply[..split].to_vec()).unwrap();
        let body = reply[split + 4..].to_vec();
        let mut lines = head.split("\r\n");
        let status = lines.next().unwrap().to_string();
        let headers = lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_ascii_lowercase(), value.to_string()))
            .collect();
        (status, headers, body)
    }

    fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
        headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn served() -> (TestDir, SocketAddr) {
        let dir = TestDir::new("serve");
        let pack: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
        dir.write("data/pack.bin", &pack);
        dir.write("pkg/game_bg.wasm", b"\0asm\x01\0\0\0");
        dir.write("index.html", b"<!doctype html>");
        let address = start(dir.path());
        (dir, address)
    }

    #[test]
    fn a_tail_range_returns_exactly_those_bytes() {
        let (_dir, address) = served();
        let (status, headers, body) =
            request(address, "GET", "/data/pack.bin", "Range: bytes=990-999\r\n");
        assert!(status.contains("206"), "{status}");
        assert_eq!(
            header(&headers, "content-range"),
            Some("bytes 990-999/1000")
        );
        assert_eq!(header(&headers, "content-length"), Some("10"));
        let expected: Vec<u8> = (990..1000).map(|index| (index % 256) as u8).collect();
        assert_eq!(body, expected);
        assert_eq!(header(&headers, "cache-control"), Some("no-cache"));
    }

    #[test]
    fn a_range_past_the_end_is_416_with_the_size() {
        let (_dir, address) = served();
        let (status, headers, _) = request(
            address,
            "GET",
            "/data/pack.bin",
            "Range: bytes=1000-1009\r\n",
        );
        assert!(status.contains("416"), "{status}");
        assert_eq!(header(&headers, "content-range"), Some("bytes */1000"));
    }

    #[test]
    fn head_reports_the_size_without_a_body() {
        let (_dir, address) = served();
        let (status, headers, body) = request(address, "HEAD", "/data/pack.bin", "");
        assert!(status.contains("200"), "{status}");
        assert_eq!(header(&headers, "content-length"), Some("1000"));
        assert_eq!(header(&headers, "accept-ranges"), Some("bytes"));
        assert!(body.is_empty());
    }

    #[test]
    fn wasm_has_its_mime_type_and_the_root_serves_the_page() {
        let (_dir, address) = served();
        let (status, headers, _) = request(address, "GET", "/pkg/game_bg.wasm", "");
        assert!(status.contains("200"), "{status}");
        assert_eq!(header(&headers, "content-type"), Some("application/wasm"));
        let (status, _, body) = request(address, "GET", "/", "");
        assert!(status.contains("200"), "{status}");
        assert_eq!(body, b"<!doctype html>");
        let (status, _, _) = request(address, "GET", "/missing.png", "");
        assert!(status.contains("404"), "{status}");
    }
}
