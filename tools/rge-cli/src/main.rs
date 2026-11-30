//! `cargo-rge`: builds and packages games made with `rge-engine`
//! (ADR 0103).
//!
//! Installed with `cargo install rge-cli`, it runs as `cargo rge <command>`
//! (Cargo then passes `rge` as the first argument, which is dropped here) or
//! as `cargo-rge <command>`. Commands:
//!
//! - `web`: a browser build in one directory, optionally served (`web.rs`);
//! - `asset-index`: writes `asset-index.txt` for a content directory
//!   (`asset_index.rs`).
//!
//! Choosing the game, its content root and metadata is `project.rs`; copying
//! assets is `assets.rs`; running Cargo and reading what it built is
//! `artifact.rs`. Those are shared by every packaging command. The tool
//! depends on no engine crate: it drives Cargo and wasm-bindgen as programs.

mod artifact;
mod asset_index;
mod assets;
mod export_dir;
mod lock;
mod project;
mod serve;
mod wasm_bindgen;
mod web;

#[cfg(test)]
mod test_dir;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use crate::project::PackageChoice;

/// The name Cargo puts before the arguments of `cargo rge …`.
const CARGO_SUBCOMMAND: &str = "rge";

#[derive(Debug, Parser)]
#[command(name = "cargo-rge", bin_name = "cargo rge", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build the game for the browser into one directory, and optionally serve it.
    Web(WebArgs),
    /// Write asset-index.txt at the root of a content directory.
    AssetIndex {
        /// The directory to index (the web asset root, for example).
        dir: PathBuf,
    },
}

/// Which package of which workspace.
#[derive(Debug, Args)]
struct PackageArgs {
    /// The game's Cargo.toml, or its workspace's.
    #[arg(long, value_name = "PATH")]
    manifest_path: Option<PathBuf>,
    /// The game's package, when the workspace has several.
    #[arg(short, long, value_name = "NAME")]
    package: Option<String>,
}

#[derive(Debug, Args)]
struct WebArgs {
    #[command(flatten)]
    package: PackageArgs,
    /// Build with the release profile.
    #[arg(long)]
    release: bool,
    /// Features of the game to enable (none by default).
    #[arg(long, short = 'F', value_name = "FEATURES")]
    features: Vec<String>,
    /// The export folder [default: <target dir>/rge-web/<package>]. rge
    /// empties and rewrites this folder; don't keep your own files in it.
    #[arg(long, value_name = "DIR")]
    out: Option<PathBuf>,
    /// A content-root-relative directory to bundle, instead of the
    /// manifest's `assets` (repeatable).
    #[arg(long = "assets", value_name = "DIR")]
    assets: Vec<String>,
    /// The wasm-bindgen executable [default: wasm-bindgen on the PATH].
    #[arg(long, value_name = "PATH")]
    wasm_bindgen: Option<PathBuf>,
    /// Serve the export after building it.
    #[arg(long)]
    serve: bool,
    /// The port to serve on.
    #[arg(long, default_value_t = 3000, requires = "serve")]
    port: u16,
    /// The address to serve on.
    #[arg(long, default_value = "127.0.0.1", requires = "serve")]
    host: String,
}

/// The process arguments without the `rge` Cargo adds for `cargo rge`.
fn arguments(mut arguments: Vec<OsString>) -> Vec<OsString> {
    if arguments
        .get(1)
        .is_some_and(|first| first == CARGO_SUBCOMMAND)
    {
        arguments.remove(1);
    }
    arguments
}

fn main() -> ExitCode {
    let cli = Cli::parse_from(arguments(std::env::args_os().collect()));
    let result = match cli.command {
        Command::Web(args) => web::run(&web::WebOptions {
            package: PackageChoice {
                manifest_path: args.package.manifest_path,
                package: args.package.package,
            },
            release: args.release,
            features: args.features,
            out: args.out,
            assets: args.assets,
            wasm_bindgen: args.wasm_bindgen,
            serve: args.serve.then_some((args.host, args.port)),
        }),
        Command::AssetIndex { dir } => asset_index::run(&dir),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn parse(line: &[&str]) -> Result<Cli, clap::Error> {
        let line: Vec<OsString> = line.iter().map(OsString::from).collect();
        Cli::try_parse_from(arguments(line))
    }

    #[test]
    fn runs_as_a_cargo_subcommand_and_directly() {
        for line in [
            &["cargo-rge", "rge", "asset-index", "site"][..],
            &["cargo-rge", "asset-index", "site"][..],
        ] {
            let cli = parse(line).unwrap();
            assert!(matches!(cli.command, Command::AssetIndex { dir } if dir == Path::new("site")));
        }
    }

    #[test]
    fn web_options_parse() {
        let cli = parse(&[
            "cargo-rge",
            "rge",
            "web",
            "-p",
            "game",
            "--release",
            "--assets",
            "a",
            "--assets",
            "b",
            "--serve",
            "--port",
            "8080",
        ])
        .unwrap();
        let Command::Web(args) = cli.command else {
            panic!("not web");
        };
        assert_eq!(args.package.package.as_deref(), Some("game"));
        assert!(args.release && args.serve);
        assert_eq!(args.assets, ["a", "b"]);
        assert_eq!((args.host.as_str(), args.port), ("127.0.0.1", 8080));
        // A port means nothing without --serve.
        assert!(parse(&["cargo-rge", "web", "--port", "8080"]).is_err());
        assert!(parse(&["cargo-rge", "web"]).is_ok());
    }
}
