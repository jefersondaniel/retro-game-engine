//! Xcode's command-line tools as [`Step`]s: built as values, so tests can
//! check each command line, then run with the line shown first.

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

/// One program run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) program: OsString,
    pub(crate) arguments: Vec<OsString>,
}

impl Step {
    pub(crate) fn new(program: impl Into<OsString>, arguments: Vec<OsString>) -> Self {
        Self {
            program: program.into(),
            arguments,
        }
    }

    /// The command line as shown.
    pub(crate) fn line(&self) -> String {
        let mut parts = vec![self.program.to_string_lossy().into_owned()];
        parts.extend(
            self.arguments
                .iter()
                .map(|argument| argument.to_string_lossy().into_owned()),
        );
        parts.join(" ")
    }

    /// Runs the command; a failure is an error naming it.
    pub(crate) fn run(&self) -> Result<()> {
        eprintln!("+ {}", self.line());
        let status = Command::new(&self.program)
            .args(&self.arguments)
            .status()
            .with_context(|| format!("starting {}", self.program.to_string_lossy()))?;
        if !status.success() {
            bail!("{} failed ({status})", self.program.to_string_lossy());
        }
        Ok(())
    }

    /// Runs the command and returns its standard output.
    pub(crate) fn output(&self) -> Result<String> {
        self.output_with_input(&[])
    }

    /// Runs the command with `input` on its standard input and returns its
    /// standard output.
    pub(crate) fn output_with_input(&self, input: &[u8]) -> Result<String> {
        let mut child = Command::new(&self.program)
            .args(&self.arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("starting {}", self.program.to_string_lossy()))?;
        let mut stdin = child.stdin.take().expect("stdin is piped");
        // A writer thread, so a child that prints much before reading all
        // of its input cannot block both sides.
        let input = input.to_vec();
        let writer = std::thread::spawn(move || stdin.write_all(&input));
        let output = child
            .wait_with_output()
            .with_context(|| format!("waiting for {}", self.program.to_string_lossy()))?;
        writer
            .join()
            .expect("the input writer does not panic")
            .with_context(|| format!("writing to {}", self.program.to_string_lossy()))?;
        if !output.status.success() {
            bail!("`{}` failed ({})", self.line(), output.status);
        }
        String::from_utf8(output.stdout).with_context(|| format!("reading `{}`", self.line()))
    }
}

/// `name` in a folder of the `PATH`, if any.
pub(crate) fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}
