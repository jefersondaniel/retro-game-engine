//! The entitlements a device build is signed with.
//!
//! As in Xcode, the provisioning profile is a ceiling, not a list to copy:
//! its `Entitlements` say what an app *may* have, often with wildcards
//! (`application-identifier = TEAM.*`, `icloud-services = *`) that a device
//! refuses in a signature. The app signs what it declares:
//!
//! - a base rge derives: `application-identifier` = `<prefix>.<bundle id>`
//!   (the prefix being the profile's `ApplicationIdentifierPrefix`, else its
//!   `TeamIdentifier`), `com.apple.developer.team-identifier`,
//!   `get-task-allow` as the profile has it (development profiles allow a
//!   debugger), and `keychain-access-groups = [<application identifier>]`
//!   when the profile allows that group;
//! - the game's own entitlements plist (`[package.metadata.rge.ios]
//!   entitlements`), for capabilities such as push (`aps-environment =
//!   development`), iCloud, app groups or shared keychains. A declared
//!   `keychain-access-groups` replaces the generated one, in its order;
//!   `application-identifier` and the team identifier stay rge's.
//!
//! Every key the game declares must be one the profile has, and is checked
//! in two steps ([`check_declared`]):
//!
//! 1. its type, from Apple's documented app-side type for the known keys
//!    ([`KEY_TYPES`]: an array of strings, a string or a boolean; any other
//!    key may be a string or an array of strings). Arrays must not be
//!    empty;
//! 2. its values against the profile's choices: a profile string is one
//!    choice and an array's items are the choices, whatever the app-side
//!    type (a profile may allow `["Development", "Production"]` for a
//!    string key). Each declared string must equal or match a choice; a
//!    boolean must be equal. A declared string that is a profile wildcard
//!    itself (`*`, `TEAM.*`) is refused, and so is `*` anywhere in a
//!    declared value, except for keys whose values Apple defines with
//!    wildcards (`applinks:*.example.com` in associated domains).
//!
//! A failure names the key and what the profile allows. Nothing else is
//! taken from the profile.
//!
//! The profile's `application-identifier` must cover the bundle id: equal to
//! `<prefix>.<bundle id>`, or a pattern ending in `*` that it starts with.

use anyhow::{bail, Context, Result};
use plist::{Dictionary, Value};

const APPLICATION_IDENTIFIER: &str = "application-identifier";
const TEAM_IDENTIFIER: &str = "com.apple.developer.team-identifier";
const KEYCHAIN_GROUPS: &str = "keychain-access-groups";
const GET_TASK_ALLOW: &str = "get-task-allow";
/// The wildcard character of profile values.
const WILDCARD: char = '*';
/// The keys rge derives and a game may not change.
const FIXED: [&str; 2] = [APPLICATION_IDENTIFIER, TEAM_IDENTIFIER];

/// The app-side type of an entitlement value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Strings,
    String,
    Boolean,
}

/// A known key: its type, and whether its values may hold `*`.
struct KeyType {
    key: &'static str,
    kind: Kind,
    wildcards: bool,
}

/// Apple's documented types for the entitlements games commonly declare,
/// from each key's page under
/// <https://developer.apple.com/documentation/bundleresources/entitlements>
/// (`keychain-access-groups`, `com.apple.security.application-groups`,
/// `com.apple.developer.icloud-services`,
/// `com.apple.developer.icloud-container-identifiers`,
/// `com.apple.developer.ubiquity-container-identifiers`,
/// `com.apple.developer.associated-domains`,
/// `com.apple.developer.icloud-container-environment`,
/// `com.apple.developer.ubiquity-kvstore-identifier`, `aps-environment`,
/// `get-task-allow`). Only associated domains define values with `*`
/// (`applinks:*.example.com`).
const KEY_TYPES: [KeyType; 10] = [
    KeyType {
        key: KEYCHAIN_GROUPS,
        kind: Kind::Strings,
        wildcards: false,
    },
    KeyType {
        key: "com.apple.security.application-groups",
        kind: Kind::Strings,
        wildcards: false,
    },
    KeyType {
        key: "com.apple.developer.icloud-services",
        kind: Kind::Strings,
        wildcards: false,
    },
    KeyType {
        key: "com.apple.developer.icloud-container-identifiers",
        kind: Kind::Strings,
        wildcards: false,
    },
    KeyType {
        key: "com.apple.developer.ubiquity-container-identifiers",
        kind: Kind::Strings,
        wildcards: false,
    },
    KeyType {
        key: "com.apple.developer.associated-domains",
        kind: Kind::Strings,
        wildcards: true,
    },
    KeyType {
        key: "com.apple.developer.icloud-container-environment",
        kind: Kind::String,
        wildcards: false,
    },
    KeyType {
        key: "com.apple.developer.ubiquity-kvstore-identifier",
        kind: Kind::String,
        wildcards: false,
    },
    KeyType {
        key: "aps-environment",
        kind: Kind::String,
        wildcards: false,
    },
    KeyType {
        key: GET_TASK_ALLOW,
        kind: Kind::Boolean,
        wildcards: false,
    },
];

/// The entitlements for `bundle_id` from a decoded profile (the XML
/// `security cms -D` prints) and the game's `declared` ones.
pub(crate) fn for_bundle(
    profile: &[u8],
    bundle_id: &str,
    declared: Option<&Dictionary>,
) -> Result<Dictionary> {
    let profile: Value =
        plist::from_bytes(profile).context("reading the decoded provisioning profile")?;
    let profile = profile
        .as_dictionary()
        .context("the provisioning profile is not a dictionary")?;
    let allowed = profile
        .get("Entitlements")
        .and_then(Value::as_dictionary)
        .context("the provisioning profile has no Entitlements")?;
    let prefix = first_string(profile, "ApplicationIdentifierPrefix")
        .or_else(|| first_string(profile, "TeamIdentifier"))
        .context(
            "the provisioning profile names no ApplicationIdentifierPrefix or TeamIdentifier",
        )?;
    let pattern = allowed
        .get(APPLICATION_IDENTIFIER)
        .and_then(Value::as_string)
        .context("the provisioning profile's Entitlements have no application-identifier")?;
    let identifier = format!("{prefix}.{bundle_id}");
    if !matches(pattern, &identifier) {
        bail!(
            "the provisioning profile is for {pattern}, not bundle id {bundle_id} ({identifier}); pass --bundle-id with an id the profile covers, or use a profile for this one"
        );
    }

    let mut entitlements = Dictionary::new();
    entitlements.insert(
        APPLICATION_IDENTIFIER.into(),
        Value::String(identifier.clone()),
    );
    let team = allowed
        .get(TEAM_IDENTIFIER)
        .and_then(Value::as_string)
        .or_else(|| first_string(profile, "TeamIdentifier"));
    if let Some(team) = team {
        entitlements.insert(TEAM_IDENTIFIER.into(), Value::String(team.to_string()));
    }
    if let Some(allow) = allowed.get(GET_TASK_ALLOW).and_then(Value::as_boolean) {
        entitlements.insert(GET_TASK_ALLOW.into(), Value::Boolean(allow));
    }
    let groups = Value::Array(vec![Value::String(identifier.clone())]);
    if allowed
        .get(KEYCHAIN_GROUPS)
        .is_some_and(|allowed| check_declared(KEYCHAIN_GROUPS, allowed, &groups).is_ok())
    {
        entitlements.insert(KEYCHAIN_GROUPS.into(), groups);
    }

    for (key, wanted) in declared.into_iter().flatten() {
        let Some(ceiling) = allowed.get(key) else {
            bail!(
                "entitlement {key} is not in the provisioning profile; enable the capability for the app id in your developer account and download the profile again, or remove it"
            );
        };
        check_declared(key, ceiling, wanted)?;
        if FIXED.contains(&key.as_str()) && entitlements.get(key) != Some(wanted) {
            bail!(
                "entitlement {key} = {} conflicts with the {} rge signs for this bundle id; remove it from the game's entitlements",
                show(wanted),
                entitlements.get(key).map(show).unwrap_or_default()
            );
        }
        entitlements.insert(key.clone(), wanted.clone());
    }
    Ok(entitlements)
}

/// Checks the game's value `wanted` for `key` against the profile's
/// `ceiling`; see the module comment.
fn check_declared(key: &str, ceiling: &Value, wanted: &Value) -> Result<()> {
    let known = KEY_TYPES.iter().find(|known| known.key == key);
    let wildcards = known.is_some_and(|known| known.wildcards);
    let refuse = || -> Result<()> {
        bail!(
            "entitlement {key} = {} is not allowed by the provisioning profile, which allows {}",
            show(wanted),
            show(ceiling)
        )
    };
    let kind = known.map(|known| known.kind);
    let values: Vec<&str> = match (kind, wanted) {
        (Some(Kind::Boolean), Value::Boolean(value)) => {
            return match ceiling.as_boolean() {
                Some(allowed) if allowed == *value => Ok(()),
                _ => refuse(),
            };
        }
        (Some(Kind::String) | None, Value::String(value)) => vec![value.as_str()],
        (Some(Kind::Strings) | None, Value::Array(items)) if !items.is_empty() => {
            match items
                .iter()
                .map(Value::as_string)
                .collect::<Option<Vec<_>>>()
            {
                Some(values) => values,
                None => bail!("entitlement {key}: every item must be a string"),
            }
        }
        _ => bail!(
            "entitlement {key} = {} has the wrong type; Apple's type for it is {}",
            show(wanted),
            match kind {
                Some(Kind::Strings) => "a non-empty array of strings",
                Some(Kind::String) => "a string",
                Some(Kind::Boolean) => "a boolean",
                None => "a string or a non-empty array of strings",
            }
        ),
    };
    let choices: Vec<&str> = match ceiling {
        Value::String(choice) => vec![choice.as_str()],
        Value::Array(items) => items.iter().filter_map(Value::as_string).collect(),
        _ => Vec::new(),
    };
    for value in values {
        if choices
            .iter()
            .any(|choice| choice.contains(WILDCARD) && *choice == value)
        {
            bail!(
                "entitlement {key} declares the profile's wildcard {value:?} itself; declare the concrete value the app uses"
            );
        }
        if value.contains(WILDCARD) && !wildcards {
            bail!(
                "entitlement {key} value {value:?} holds `*`; declare the concrete value the app uses"
            );
        }
        if !choices.iter().any(|choice| matches(choice, value)) {
            return refuse();
        }
    }
    Ok(())
}

/// Whether `value` matches profile pattern `pattern`, where each `*` stands
/// for any non-empty text (`*`, `TEAM.*`, `TEAM.com.example.*`).
fn matches(pattern: &str, value: &str) -> bool {
    let mut parts = pattern.split(WILDCARD);
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = value.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    if parts.is_empty() {
        return rest.is_empty();
    }
    for (index, part) in parts.iter().enumerate() {
        if index + 1 == parts.len() {
            return rest.len() > part.len() && rest.ends_with(part);
        }
        // The wildcard before `part` takes at least one character.
        let Some(found) = rest.get(1..).and_then(|tail| tail.find(part)) else {
            return false;
        };
        rest = &rest[1 + found + part.len()..];
    }
    false
}

/// A value as an error message shows it.
fn show(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        Value::Boolean(flag) => flag.to_string(),
        Value::Integer(number) => number.to_string(),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(show).collect::<Vec<_>>().join(", ")
        ),
        other => format!("{other:?}"),
    }
}

/// The first string of an array value, as profiles list prefixes and teams.
fn first_string<'a>(dictionary: &'a Dictionary, key: &str) -> Option<&'a str> {
    dictionary.get(key)?.as_array()?.first()?.as_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A decoded development profile in the shape of Apple's example in
    /// TN2415, trimmed: a wildcard app id, a wildcard iCloud key-value
    /// store, any iCloud service, any associated domain, push and a
    /// keychain wildcard.
    fn profile(application_identifier: &str) -> Vec<u8> {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>AppIDName</key><string>Development</string>
  <key>ApplicationIdentifierPrefix</key><array><string>AB12CD34EF</string></array>
  <key>Entitlements</key>
  <dict>
    <key>application-identifier</key><string>{application_identifier}</string>
    <key>keychain-access-groups</key><array><string>AB12CD34EF.*</string><string>com.apple.token</string></array>
    <key>get-task-allow</key><true/>
    <key>com.apple.developer.team-identifier</key><string>AB12CD34EF</string>
    <key>com.apple.developer.ubiquity-kvstore-identifier</key><string>AB12CD34EF.*</string>
    <key>com.apple.developer.icloud-services</key><string>*</string>
    <key>com.apple.developer.associated-domains</key><string>*</string>
    <key>com.apple.developer.icloud-container-identifiers</key><array><string>iCloud.com.example.game</string></array>
    <key>aps-environment</key><string>development</string>
    <key>com.apple.developer.icloud-container-environment</key><array><string>Development</string><string>Production</string></array>
    <key>com.apple.developer.nfc.readersession.formats</key><array><string>NDEF</string><string>TAG</string></array>
  </dict>
  <key>TeamIdentifier</key><array><string>AB12CD34EF</string></array>
  <key>Version</key><integer>1</integer>
</dict>
</plist>"#
        )
        .into_bytes()
    }

    fn dictionary(entries: &[(&str, Value)]) -> Dictionary {
        let mut dictionary = Dictionary::new();
        for (key, value) in entries {
            dictionary.insert((*key).to_string(), value.clone());
        }
        dictionary
    }

    fn strings(values: &[&str]) -> Value {
        Value::Array(
            values
                .iter()
                .map(|value| Value::String((*value).into()))
                .collect(),
        )
    }

    fn text(value: &str) -> Value {
        Value::String(value.into())
    }

    fn sign(declared: Option<&Dictionary>) -> Result<Dictionary> {
        for_bundle(&profile("AB12CD34EF.*"), "com.example.game", declared)
    }

    #[test]
    fn the_base_is_concrete_and_takes_no_other_profile_keys() {
        let expected = dictionary(&[
            (APPLICATION_IDENTIFIER, text("AB12CD34EF.com.example.game")),
            (TEAM_IDENTIFIER, text("AB12CD34EF")),
            (GET_TASK_ALLOW, Value::Boolean(true)),
            (KEYCHAIN_GROUPS, strings(&["AB12CD34EF.com.example.game"])),
        ]);
        // Neither iCloud wildcard nor push reaches the signature unasked.
        assert_eq!(sign(None).unwrap(), expected);
    }

    #[test]
    fn declared_capabilities_within_the_profile_are_signed() {
        let wanted = dictionary(&[
            ("aps-environment", text("development")),
            (
                "com.apple.developer.ubiquity-kvstore-identifier",
                text("AB12CD34EF.com.example.game"),
            ),
            (
                "com.apple.developer.icloud-services",
                strings(&["CloudKit"]),
            ),
            (
                "com.apple.developer.icloud-container-identifiers",
                strings(&["iCloud.com.example.game"]),
            ),
        ]);
        let entitlements = sign(Some(&wanted)).unwrap();
        for (key, value) in &wanted {
            assert_eq!(entitlements.get(key), Some(value), "{key}");
        }
        assert_eq!(entitlements.len(), 8);
    }

    #[test]
    fn keys_the_profile_lacks_or_does_not_cover_are_refused() {
        let missing = dictionary(&[(
            "com.apple.security.application-groups",
            strings(&["group.com.example.game"]),
        )]);
        let error = sign(Some(&missing)).unwrap_err().to_string();
        assert!(
            error.contains(
                "com.apple.security.application-groups is not in the provisioning profile"
            ),
            "{error}"
        );
        let uncovered = dictionary(&[(
            "com.apple.developer.icloud-container-identifiers",
            strings(&["iCloud.com.example.other"]),
        )]);
        let error = sign(Some(&uncovered)).unwrap_err().to_string();
        assert!(
            error.contains("which allows [\"iCloud.com.example.game\"]"),
            "{error}"
        );
        let other_team = dictionary(&[(
            "com.apple.developer.ubiquity-kvstore-identifier",
            text("ZZ99.com.example.game"),
        )]);
        assert!(sign(Some(&other_team)).is_err());
        let conflict = dictionary(&[(APPLICATION_IDENTIFIER, text("AB12CD34EF.com.example.x"))]);
        assert!(sign(Some(&conflict)).is_err());
    }

    #[test]
    fn declared_strings_may_hold_what_the_profiles_wildcard_covers() {
        // Apple's example: universal links under associated-domains `*`.
        let links = dictionary(&[(
            "com.apple.developer.associated-domains",
            strings(&["applinks:*.example.com", "webcredentials:example.com"]),
        )]);
        let entitlements = sign(Some(&links)).unwrap();
        assert_eq!(
            entitlements.get("com.apple.developer.associated-domains"),
            links.get("com.apple.developer.associated-domains")
        );
        // But not a pattern wider than the profile's.
        let wider = dictionary(&[(
            "com.apple.developer.ubiquity-kvstore-identifier",
            text("ZZ99.*"),
        )]);
        assert!(sign(Some(&wider)).is_err());
    }

    #[test]
    fn types_follow_apple_and_values_the_profiles_choices() {
        for (key, value) in [
            // An array for a string key.
            ("aps-environment", strings(&["development"])),
            (
                "com.apple.developer.icloud-container-environment",
                strings(&["Development"]),
            ),
            // A string for an array key, even under the profile's `*`.
            ("com.apple.developer.icloud-services", text("CloudKit")),
            // An empty array, even under a wildcard.
            ("com.apple.developer.icloud-services", strings(&[])),
            // A string under a boolean, a boolean that differs.
            (GET_TASK_ALLOW, text("true")),
            (GET_TASK_ALLOW, Value::Boolean(false)),
            // A boolean under a string.
            ("aps-environment", Value::Boolean(true)),
            (
                "com.apple.developer.icloud-container-identifiers",
                text("iCloud.com.example.game"),
            ),
            // An item the profile's choices do not hold.
            (KEYCHAIN_GROUPS, strings(&["com.apple.other"])),
            // A key outside the table: a choice it lacks, or a `*`.
            (
                "com.apple.developer.nfc.readersession.formats",
                strings(&["ISO15693"]),
            ),
            (
                "com.apple.developer.nfc.readersession.formats",
                strings(&["T*"]),
            ),
        ] {
            let error = sign(Some(&dictionary(&[(key, value)])));
            assert!(error.is_err(), "{key} accepted");
        }
        for (key, value) in [
            // A string key whose profile lists the choices.
            (
                "com.apple.developer.icloud-container-environment",
                text("Development"),
            ),
            (
                "com.apple.developer.icloud-services",
                strings(&["CloudKit"]),
            ),
            (
                "com.apple.developer.icloud-services",
                strings(&["CloudKit", "CloudDocuments"]),
            ),
            (KEYCHAIN_GROUPS, strings(&["AB12CD34EF.shared.accounts"])),
            (
                "com.apple.developer.nfc.readersession.formats",
                strings(&["TAG"]),
            ),
            (
                "com.apple.developer.nfc.readersession.formats",
                text("NDEF"),
            ),
        ] {
            assert!(
                sign(Some(&dictionary(&[(key, value.clone())]))).is_ok(),
                "{key} = {value:?}"
            );
        }
    }

    #[test]
    fn a_profiles_wildcard_declared_as_is_is_refused() {
        for (key, value) in [
            ("com.apple.developer.icloud-services", strings(&["*"])),
            (
                "com.apple.developer.icloud-services",
                strings(&["CloudKit", "*"]),
            ),
            // A pattern of its own, where only associated domains allow one.
            (KEYCHAIN_GROUPS, strings(&["AB12CD34EF.shared.*"])),
            (
                "com.apple.developer.ubiquity-kvstore-identifier",
                text("AB12CD34EF.*"),
            ),
            (KEYCHAIN_GROUPS, strings(&["AB12CD34EF.*"])),
        ] {
            let error = sign(Some(&dictionary(&[(key, value)])))
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("declare the concrete value"),
                "{key}: {error}"
            );
        }
    }

    #[test]
    fn declared_keychain_groups_replace_the_generated_one_in_order() {
        // Apple's shared keychain example: the app's own group and a
        // group shared with the team's other apps.
        let groups = strings(&[
            "AB12CD34EF.com.example.shared",
            "AB12CD34EF.com.example.game",
        ]);
        let entitlements = sign(Some(&dictionary(&[(KEYCHAIN_GROUPS, groups.clone())]))).unwrap();
        assert_eq!(entitlements.get(KEYCHAIN_GROUPS), Some(&groups));
        let foreign = strings(&["ZZ99.com.example.shared"]);
        assert!(sign(Some(&dictionary(&[(KEYCHAIN_GROUPS, foreign)]))).is_err());
        // The app id and team stay rge's.
        let team = dictionary(&[(TEAM_IDENTIFIER, text("AB12CD34EF"))]);
        assert!(sign(Some(&team)).is_ok());
    }

    #[test]
    fn the_profile_must_cover_the_bundle_id() {
        let exact = profile("AB12CD34EF.com.example.game");
        assert!(for_bundle(&exact, "com.example.game", None).is_ok());
        let error = for_bundle(&exact, "com.example.other", None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not bundle id com.example.other"), "{error}");
        let partial = profile("AB12CD34EF.com.example.*");
        assert!(for_bundle(&partial, "com.example.game", None).is_ok());
        assert!(for_bundle(&partial, "org.example.game", None).is_err());
    }

    #[test]
    fn patterns_match_as_profiles_mean_them() {
        assert!(matches("*", "CloudKit"));
        assert!(!matches("*", ""));
        assert!(matches("AB.*", "AB.com.x"));
        assert!(!matches("AB.*", "AB."));
        assert!(!matches("AB.*", "CD.com.x"));
        assert!(matches("AB.com.example.*", "AB.com.example.game"));
        assert!(matches("a*b*c", "axbyc"));
        assert!(!matches("a*b*c", "abc"));
        assert!(matches("exact", "exact"));
        assert!(!matches("exact", "exactly"));
    }

    #[test]
    fn a_profile_without_entitlements_is_an_error() {
        let error = for_bundle(b"<plist version=\"1.0\"><dict/></plist>", "a.b", None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no Entitlements"), "{error}");
    }
}
