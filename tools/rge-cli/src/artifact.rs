//! Building the game with Cargo and finding the files it produced.
//!
//! [`CargoBuild::run`] runs `cargo build` (or `cargo rustc` when the final
//! crate needs flags of its own) for the selected package with
//! `--message-format=json` and takes the output paths
//! from Cargo's `compiler-artifact` messages. Nothing is derived from the
//! package name: a custom `[lib] name`, a `[[bin]]` with its own name, a
//! custom target directory and `CARGO_TARGET_DIR` all resolve to the file
//! Cargo really wrote. The web export asks for the wasm library and the
//! Android packager for the `.so`; the iOS packager will ask for the
//! executable the same way.
//!
//! Diagnostics reach the terminal as Cargo would show them: each
//! `compiler-message` carries rustc's rendering (in colour when stderr is a
//! terminal), printed to stderr as it arrives. Reading them is what lets a
//! build that fails for want of a target's standard library (E0463,
//! "can't find crate for `std`") end in a [`MissingStd`] error naming the
//! target, after rustc's own message; which compiler Cargo uses is never
//! guessed.

use std::ffi::OsString;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
use cargo_metadata::diagnostic::Diagnostic;
use cargo_metadata::{Message, PackageId, TargetKind};

use crate::project::Project;

/// Which of the package's targets to build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TargetSelection {
    /// The library (`--lib`).
    Lib,
    /// One binary (`--bin NAME`).
    #[allow(dead_code)] // The iOS packager selects the game's executable.
    Bin(String),
}

/// One `cargo build` of the selected package.
#[derive(Debug, Clone)]
pub(crate) struct CargoBuild<'a> {
    pub(crate) project: &'a Project,
    /// `--target`; `None` builds for the host.
    pub(crate) target: Option<&'a str>,
    pub(crate) release: bool,
    /// `--features`, passed as given.
    pub(crate) features: &'a [String],
    pub(crate) selection: TargetSelection,
    /// Variables set on the Cargo child only (the Android NDK's tools).
    pub(crate) env: &'a [(String, OsString)],
    /// Flags for the selected target's own `rustc` only: when any are given
    /// the build is `cargo rustc … -- <flags>`, so dependencies and the
    /// caller's `RUSTFLAGS` and config are untouched.
    pub(crate) rustc_flags: &'a [&'a str],
}

impl CargoBuild<'_> {
    /// The Cargo arguments, after `cargo`.
    pub(crate) fn arguments(&self) -> Vec<OsString> {
        let command = if self.rustc_flags.is_empty() {
            "build"
        } else {
            "rustc"
        };
        let mut arguments: Vec<OsString> = vec![
            command.into(),
            "--manifest-path".into(),
            self.project.manifest_path.clone().into(),
            "-p".into(),
            self.project.name.clone().into(),
            message_format().into(),
        ];
        if let Some(target) = self.target {
            arguments.extend(["--target".into(), target.into()]);
        }
        if self.release {
            arguments.push("--release".into());
        }
        for features in self.features {
            arguments.extend(["--features".into(), features.into()]);
        }
        match &self.selection {
            TargetSelection::Lib => arguments.push("--lib".into()),
            TargetSelection::Bin(name) => arguments.extend(["--bin".into(), name.into()]),
        }
        if !self.rustc_flags.is_empty() {
            arguments.push("--".into());
            arguments.extend(self.rustc_flags.iter().map(OsString::from));
        }
        arguments
    }

    /// Builds, and returns the paths of the selected target's artifacts.
    pub(crate) fn run(&self) -> Result<Vec<PathBuf>> {
        let arguments = self.arguments();
        let shown: Vec<_> = arguments
            .iter()
            .map(|argument| argument.to_string_lossy())
            .collect();
        eprintln!("+ cargo {}", shown.join(" "));
        let mut child = Command::new(cargo())
            .args(&arguments)
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .stdout(Stdio::piped())
            .spawn()
            .context("starting cargo")?;
        let stdout = child.stdout.take().expect("stdout is piped");
        let mut messages = Vec::new();
        let mut missing_std = None;
        for message in Message::parse_stream(BufReader::new(stdout)) {
            let message = message.context("reading cargo's build messages")?;
            match &message {
                Message::CompilerMessage(compiler) => {
                    if let Some(rendered) = &compiler.message.rendered {
                        eprint!("{rendered}");
                    }
                    missing_std = missing_std.or_else(|| missing_std_target(&compiler.message));
                }
                // Not JSON: a proc macro's print, or a build script's output
                // with -vv. Cargo would show it on stdout, so it goes there.
                Message::TextLine(line) => println!("{line}"),
                _ => {}
            }
            messages.push(message);
        }
        let status = child.wait().context("waiting for cargo")?;
        if !status.success() {
            if let Some(triple) = missing_std
                .or_else(|| self.target.map(str::to_string))
                .filter(|_| missing_std_seen(&messages))
            {
                return Err(MissingStd { triple }.into());
            }
            bail!("cargo build failed ({status})");
        }
        Ok(artifacts(messages, &self.project.id, &self.selection))
    }
}

/// `--message-format` for the build: rustc's renderings in colour or not,
/// as [`format_for`] decides from `CARGO_TERM_COLOR` and stderr.
fn message_format() -> &'static str {
    use std::io::IsTerminal;
    format_for(
        std::env::var("CARGO_TERM_COLOR").ok().as_deref(),
        std::io::stderr().is_terminal(),
    )
}

/// Colour as Cargo chooses it: `CARGO_TERM_COLOR=always` or `never` wins,
/// and `auto` (or unset, or anything else) colours only a terminal.
/// `term.color` in Cargo's config files is not read: finding the config
/// Cargo would use means repeating its search, so set the variable instead.
fn format_for(color: Option<&str>, stderr_is_terminal: bool) -> &'static str {
    let colour = match color {
        Some("always") => true,
        Some("never") => false,
        _ => stderr_is_terminal,
    };
    if colour {
        "--message-format=json-diagnostic-rendered-ansi"
    } else {
        "--message-format=json"
    }
}

/// A build failed because the standard library of `triple` is missing,
/// which `rustup target add` installs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MissingStd {
    pub(crate) triple: String,
}

impl std::fmt::Display for MissingStd {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "the Rust standard library for {0} is not installed; run `rustup target add {0}`",
            self.triple
        )
    }
}

impl std::error::Error for MissingStd {}

/// Whether `message` is E0463 for `std` or `core`.
fn is_missing_std(message: &Diagnostic) -> bool {
    message
        .code
        .as_ref()
        .is_some_and(|code| code.code == "E0463")
        && (message.message.contains("`std`") || message.message.contains("`core`"))
}

/// The target rustc names in an E0463 for `std`/`core` ("the `X` target
/// may not be installed"), when it names one.
fn missing_std_target(message: &Diagnostic) -> Option<String> {
    if !is_missing_std(message) {
        return None;
    }
    message.children.iter().find_map(|child| {
        let rest = child.message.strip_prefix("the `")?;
        let (triple, tail) = rest.split_once('`')?;
        tail.starts_with(" target may not be installed")
            .then(|| triple.to_string())
    })
}

fn missing_std_seen(messages: &[Message]) -> bool {
    messages.iter().any(|message| {
        matches!(message, Message::CompilerMessage(compiler) if is_missing_std(&compiler.message))
    })
}

/// The Cargo executable: the one running this subcommand (`CARGO`), else
/// `cargo` on the `PATH`.
pub(crate) fn cargo() -> PathBuf {
    std::env::var_os("CARGO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("cargo"))
}

/// The files of `package`'s selected target among Cargo's messages.
pub(crate) fn artifacts(
    messages: impl IntoIterator<Item = Message>,
    package: &PackageId,
    selection: &TargetSelection,
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for message in messages {
        let Message::CompilerArtifact(artifact) = message else {
            continue;
        };
        if &artifact.package_id != package {
            continue;
        }
        let kinds = &artifact.target.kind;
        let wanted = match selection {
            TargetSelection::Lib => kinds.iter().any(|kind| {
                matches!(
                    kind,
                    TargetKind::Lib
                        | TargetKind::RLib
                        | TargetKind::CDyLib
                        | TargetKind::DyLib
                        | TargetKind::StaticLib
                )
            }),
            TargetSelection::Bin(name) => {
                kinds.contains(&TargetKind::Bin) && artifact.target.name == *name
            }
        };
        if wanted {
            files.extend(artifact.filenames.into_iter().map(PathBuf::from));
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `compiler-artifact` line as Cargo 1.9x writes it, for a package
    /// whose library is named `runtime` in a custom target directory.
    fn artifact_line(package: &str, name: &str, kinds: &str, files: &str) -> String {
        format!(
            r#"{{"reason":"compiler-artifact","package_id":"{package}","manifest_path":"/w/a/Cargo.toml","target":{{"kind":{kinds},"crate_types":{kinds},"name":"{name}","src_path":"/w/a/src/lib.rs","edition":"2021","doc":true,"doctest":true,"test":true}},"profile":{{"opt_level":"0","debuginfo":2,"debug_assertions":true,"overflow_checks":true,"test":false}},"features":[],"filenames":{files},"executable":null,"fresh":false}}"#
        )
    }

    #[test]
    fn library_files_come_from_the_selected_package_only() {
        let game = "path+file:///w/a#game-a@0.1.0";
        let lines = [
            artifact_line(
                "registry+https://github.com/rust-lang/crates.io-index#wasm-bindgen@0.2.122",
                "wasm_bindgen",
                r#"["lib"]"#,
                r#"["/t/wasm32-unknown-unknown/debug/deps/libwasm_bindgen.rlib"]"#,
            ),
            artifact_line(
                game,
                "runtime",
                r#"["cdylib","rlib"]"#,
                r#"["/t/wasm32-unknown-unknown/debug/runtime.wasm","/t/wasm32-unknown-unknown/debug/libruntime.rlib"]"#,
            ),
            r#"{"reason":"build-finished","success":true}"#.to_string(),
        ];
        let messages = Message::parse_stream(lines.join("\n").as_bytes())
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap();
        let id = PackageId {
            repr: game.to_string(),
        };
        let files = artifacts(messages.clone(), &id, &TargetSelection::Lib);
        assert_eq!(
            files,
            [
                PathBuf::from("/t/wasm32-unknown-unknown/debug/runtime.wasm"),
                PathBuf::from("/t/wasm32-unknown-unknown/debug/libruntime.rlib"),
            ]
        );
        assert!(artifacts(messages, &id, &TargetSelection::Bin("game-a".into())).is_empty());
    }

    #[test]
    fn flags_for_the_final_crate_turn_the_build_into_cargo_rustc() {
        let project = Project {
            name: "game".into(),
            version: "0.1.0".into(),
            id: PackageId {
                repr: "path+file:///w/game#0.1.0".into(),
            },
            manifest_path: PathBuf::from("/w/game/Cargo.toml"),
            manifest_dir: PathBuf::from("/w/game"),
            content_root: PathBuf::from("/w/game"),
            target_dir: PathBuf::from("/w/target"),
            settings: Default::default(),
        };
        let features = ["native".to_string()];
        let mut build = CargoBuild {
            project: &project,
            target: Some("aarch64-linux-android"),
            release: true,
            features: &features,
            selection: TargetSelection::Lib,
            env: &[],
            rustc_flags: &[],
        };
        let line = |build: &CargoBuild<'_>| {
            build
                .arguments()
                .iter()
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            line(&build),
            format!(
                "build --manifest-path /w/game/Cargo.toml -p game {} --target aarch64-linux-android --release --features native --lib",
                message_format()
            )
        );
        build.rustc_flags = &["-C", "link-arg=-Wl,-z,max-page-size=16384"];
        let rustc = line(&build);
        assert!(rustc.starts_with("rustc --manifest-path"), "{rustc}");
        assert!(
            rustc.ends_with("--lib -- -C link-arg=-Wl,-z,max-page-size=16384"),
            "{rustc}"
        );
    }

    /// rustc 1.95's E0463 for a target without its standard library, as
    /// Cargo's `--message-format=json` carries it (trimmed explanation).
    const MISSING_STD: &str = r#"{"reason":"compiler-message","package_id":"path+file:///w/e#0.1.0","manifest_path":"/w/e/Cargo.toml","target":{"kind":["lib"],"crate_types":["lib"],"name":"e","src_path":"/w/e/src/lib.rs","edition":"2021","doc":true,"doctest":true,"test":true},"message":{"rendered":"error[E0463]: can't find crate for `std`\n","$message_type":"diagnostic","children":[{"children":[],"code":null,"level":"note","message":"the `aarch64-linux-android` target may not be installed","rendered":null,"spans":[]},{"children":[],"code":null,"level":"help","message":"consider downloading the target with `rustup target add aarch64-linux-android`","rendered":null,"spans":[]}],"code":{"code":"E0463","explanation":"A crate was declared but cannot be found."},"level":"error","message":"can't find crate for `std`","spans":[]}}"#;

    #[test]
    fn a_missing_standard_library_names_its_target() {
        let messages = Message::parse_stream(MISSING_STD.as_bytes())
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap();
        let Message::CompilerMessage(compiler) = &messages[0] else {
            panic!("not a compiler message");
        };
        assert_eq!(
            missing_std_target(&compiler.message).as_deref(),
            Some("aarch64-linux-android")
        );
        assert!(missing_std_seen(&messages));
        let other = MISSING_STD.replace("E0463", "E0425");
        let messages = Message::parse_stream(other.as_bytes())
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap();
        assert!(!missing_std_seen(&messages));
        assert_eq!(
            MissingStd {
                triple: "aarch64-linux-android".into()
            }
            .to_string(),
            "the Rust standard library for aarch64-linux-android is not installed; run `rustup target add aarch64-linux-android`"
        );
    }

    #[test]
    fn colour_follows_cargo_term_color_then_the_terminal() {
        let ansi = "--message-format=json-diagnostic-rendered-ansi";
        let plain = "--message-format=json";
        assert_eq!(format_for(Some("always"), false), ansi);
        assert_eq!(format_for(Some("never"), true), plain);
        assert_eq!(format_for(Some("auto"), true), ansi);
        assert_eq!(format_for(Some("auto"), false), plain);
        assert_eq!(format_for(None, true), ansi);
        assert_eq!(format_for(None, false), plain);
    }

    #[test]
    fn plain_lines_among_the_messages_are_text_lines() {
        let lines = format!("hello from a proc macro\n{MISSING_STD}\n");
        let messages = Message::parse_stream(lines.as_bytes())
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap();
        assert!(
            matches!(&messages[0], Message::TextLine(line) if line == "hello from a proc macro")
        );
        assert!(matches!(&messages[1], Message::CompilerMessage(_)));
    }
}
