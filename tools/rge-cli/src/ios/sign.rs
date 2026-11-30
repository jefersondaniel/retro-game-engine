//! Signing the app.
//!
//! Simulator apps are signed ad hoc (`codesign --sign -`) and need no Apple
//! account. A device installs only an app whose signature carries
//! entitlements its provisioning profile allows, with the profile inside, so
//! with `IOS_SIGN_IDENTITY` and `IOS_PROVISIONING_PROFILE` set the profile is
//! decoded with `security cms -D` before the build, the app's entitlements
//! worked out from it and the game's own entitlements plist
//! (`entitlements.rs`: the profile is the ceiling, the app declares what it
//! signs), the profile copied to `embedded.mobileprovision` and the app
//! signed. Without both, a device app is left unsigned and the
//! command says so.
//!
//! Signing reads the login keychain: run device builds from a Terminal in the
//! Mac's desktop session, since over SSH `codesign` fails with
//! `errSecInternalComponent`.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use plist::Dictionary;

use super::entitlements;
use super::tools::Step;

/// The signing identity variable.
pub(crate) const IDENTITY_VARIABLE: &str = "IOS_SIGN_IDENTITY";
/// The provisioning profile variable.
pub(crate) const PROFILE_VARIABLE: &str = "IOS_PROVISIONING_PROFILE";
/// The profile's name inside the app.
pub(crate) const EMBEDDED_PROFILE: &str = "embedded.mobileprovision";
/// Where `codesign` writes the signature, inside the app.
pub(crate) const SIGNATURE_FOLDER: &str = "_CodeSignature";

/// How the app is signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Signing {
    /// Ad hoc, for the Simulator.
    AdHoc,
    /// With a team's identity and profile, for a device.
    Device { identity: String, profile: PathBuf },
    /// Not at all: a device build without an identity.
    Unsigned,
}

impl Signing {
    /// The signing for a Simulator or device build, from the variables'
    /// values.
    pub(crate) fn choose(device: bool, identity: Option<String>, profile: Option<PathBuf>) -> Self {
        match (device, identity, profile) {
            (false, _, _) => Self::AdHoc,
            (true, Some(identity), Some(profile))
                if !identity.is_empty() && !profile.as_os_str().is_empty() =>
            {
                Self::Device { identity, profile }
            }
            (true, _, _) => Self::Unsigned,
        }
    }

    /// For a device build, decodes the profile and works out the
    /// entitlements for `bundle_id` with the game's `declared` ones, before
    /// anything is built, so a profile that does not fit stops the run early.
    /// The profile is read once: the bytes decoded here are the ones
    /// embedded. `declared` (the game's entitlements plist) is read only
    /// here, for a device signature.
    pub(crate) fn prepare(
        &self,
        bundle_id: &str,
        declared: Option<&Path>,
    ) -> Result<Option<Prepared>> {
        let Self::Device { profile, .. } = self else {
            return Ok(None);
        };
        let declared = declared.map(read_declared).transpose()?;
        let bytes = fs::read(profile).with_context(|| format!("reading {}", profile.display()))?;
        let decoded = decode().output_with_input(&bytes)?;
        let entitlements =
            entitlements::for_bundle(decoded.as_bytes(), bundle_id, declared.as_ref())?;
        Ok(Some(Prepared {
            profile: bytes,
            decoded,
            entitlements,
        }))
    }

    /// Signs `app`. `work` is a folder outside the app for the decoded
    /// profile and the entitlements, named after `name`; `prepared` comes
    /// from [`prepare`](Self::prepare).
    pub(crate) fn sign(
        &self,
        app: &Path,
        work: &Path,
        name: &str,
        prepared: Option<&Prepared>,
    ) -> Result<()> {
        match (self, prepared) {
            (Self::AdHoc, _) => codesign(app, "-", None).run(),
            (Self::Unsigned, _) => Ok(()),
            (Self::Device { .. }, None) => bail!("a device signature needs its entitlements"),
            (Self::Device { identity, .. }, Some(prepared)) => {
                let embedded = app.join(EMBEDDED_PROFILE);
                fs::write(&embedded, &prepared.profile)
                    .with_context(|| format!("writing {}", embedded.display()))?;
                let decoded = work.join(format!("{name}.profile.plist"));
                fs::write(&decoded, &prepared.decoded)
                    .with_context(|| format!("writing {}", decoded.display()))?;
                let path = work.join(format!("{name}.entitlements.plist"));
                plist::Value::Dictionary(prepared.entitlements.clone())
                    .to_file_xml(&path)
                    .with_context(|| format!("writing {}", path.display()))?;
                codesign(app, identity, Some(&path)).run()
            }
        }
    }
}

/// A device signature's inputs, worked out before the build.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    /// The profile's bytes, as read once.
    profile: Vec<u8>,
    /// The profile as `security cms -D` prints it.
    decoded: String,
    entitlements: Dictionary,
}

/// Reads the game's entitlements plist (XML or binary).
fn read_declared(path: &Path) -> Result<Dictionary> {
    let value: plist::Value = plist::from_file(path)
        .with_context(|| format!("reading the entitlements {}", path.display()))?;
    value
        .into_dictionary()
        .with_context(|| format!("the entitlements {} are not a dictionary", path.display()))
}

/// `security cms -D`: the property list of the profile on standard input,
/// on standard output.
fn decode() -> Step {
    Step::new("security", vec!["cms".into(), "-D".into()])
}

fn codesign(app: &Path, identity: &str, entitlements: Option<&Path>) -> Step {
    let mut arguments: Vec<OsString> = vec!["--force".into(), "--sign".into(), identity.into()];
    if let Some(entitlements) = entitlements {
        arguments.extend(["--entitlements".into(), entitlements.into()]);
    }
    arguments.push(app.into());
    Step::new("codesign", arguments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variables_choose_the_signing() {
        let profile = Some(PathBuf::from("/p/dev.mobileprovision"));
        let identity = Some("Apple Development: A (TEAM)".to_string());
        assert_eq!(
            Signing::choose(false, identity.clone(), profile.clone()),
            Signing::AdHoc
        );
        assert_eq!(
            Signing::choose(true, None, profile.clone()),
            Signing::Unsigned
        );
        assert_eq!(
            Signing::choose(true, Some(String::new()), profile.clone()),
            Signing::Unsigned
        );
        assert!(matches!(
            Signing::choose(true, identity, profile),
            Signing::Device { .. }
        ));
    }

    #[cfg(unix)] // The paths are written with `/`.
    #[test]
    fn signing_commands() {
        let app = Path::new("/o/.rge-stage/game.app");
        assert_eq!(
            codesign(app, "-", None).line(),
            "codesign --force --sign - /o/.rge-stage/game.app"
        );
        let entitlements = Path::new("/o/.rge-stage/game.entitlements.plist");
        let signed = codesign(app, "Apple Development: A (TEAM)", Some(entitlements));
        assert_eq!(
            signed.line(),
            "codesign --force --sign Apple Development: A (TEAM) --entitlements /o/.rge-stage/game.entitlements.plist /o/.rge-stage/game.app"
        );
        // The identity stays one argument.
        assert_eq!(signed.arguments[2], "Apple Development: A (TEAM)");
        assert_eq!(decode().line(), "security cms -D");
    }
}
