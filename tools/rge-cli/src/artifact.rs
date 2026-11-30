//! Building the game with Cargo and finding the files it produced.
//!
//! [`CargoBuild::run`] runs `cargo build` (or `cargo rustc` when the final
//! crate needs flags of its own) for the selected package with
//! `--message-format=json-render-diagnostics` and takes the output paths
//! from Cargo's `compiler-artifact` messages. Nothing is derived from the
//! package name: a custom `[lib] name`, a `[[bin]]` with its own name, a
//! custom target directory and `CARGO_TARGET_DIR` all resolve to the file
//! Cargo really wrote. The web export asks for the wasm library and the
//! Android packager for the `.so`; the iOS packager will ask for the
//! executable the same way.
//!
//! Diagnostics still reach the terminal: Cargo renders them on stderr, which
//! is inherited, and only the JSON on stdout is read here.

use std::ffi::OsString;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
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
            "--message-format=json-render-diagnostics".into(),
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
        let messages = Message::parse_stream(BufReader::new(stdout))
            .collect::<std::io::Result<Vec<_>>>()
            .context("reading cargo's build messages")?;
        let status = child.wait().context("waiting for cargo")?;
        if !status.success() {
            bail!("cargo build failed ({status})");
        }
        Ok(artifacts(messages, &self.project.id, &self.selection))
    }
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
            "build --manifest-path /w/game/Cargo.toml -p game --message-format=json-render-diagnostics --target aarch64-linux-android --release --features native --lib"
        );
        build.rustc_flags = &["-C", "link-arg=-Wl,-z,max-page-size=16384"];
        let rustc = line(&build);
        assert!(rustc.starts_with("rustc --manifest-path"), "{rustc}");
        assert!(
            rustc.ends_with("--lib -- -C link-arg=-Wl,-z,max-page-size=16384"),
            "{rustc}"
        );
    }
}
