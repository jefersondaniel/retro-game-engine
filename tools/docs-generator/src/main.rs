//! Command entry point for metadata-driven documentation generation.

fn main() {
    if let Err(error) = docs_generator::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
