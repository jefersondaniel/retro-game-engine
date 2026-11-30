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
//! Every key the game declares must be one the profile has, with a value it
//! permits, by two rules:
//!
//! - the shape follows the profile ([`permits`]): under an array, a
//!   non-empty array whose items an item of it permits (equal, or matching
//!   its wildcard); under a wildcard string, a string or non-empty array
//!   matching it (a profile `*` covers anything, so `applinks:*.example.com`
//!   passes under `*`); under any other string or boolean, an equal value
//!   of the same type;
//! - no unresolved wildcards ([`unresolved`]): a declared string that is a
//!   profile pattern itself (`*`, `TEAM.*`) is refused, since the app must
//!   name the concrete store, service or group.
//!
//! Anything else is refused, with the key and what the profile allows.
//! Nothing else is taken from the profile.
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
        .is_some_and(|allowed| permits(allowed, &groups))
    {
        entitlements.insert(KEYCHAIN_GROUPS.into(), groups);
    }

    for (key, wanted) in declared.into_iter().flatten() {
        let Some(ceiling) = allowed.get(key) else {
            bail!(
                "entitlement {key} is not in the provisioning profile; enable the capability for the app id in your developer account and download the profile again, or remove it"
            );
        };
        if let Some(pattern) = unresolved(ceiling, wanted) {
            bail!(
                "entitlement {key} declares the profile's wildcard {pattern:?} itself; declare the concrete value the app uses"
            );
        }
        if !permits(ceiling, wanted) {
            bail!(
                "entitlement {key} = {} is not allowed by the provisioning profile, which allows {}",
                show(wanted),
                show(ceiling)
            );
        }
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

/// Whether the profile's `ceiling` permits `wanted`. The shape follows the
/// profile: under an array, a non-empty array whose items an item of it
/// permits; under a wildcard string, a string or a non-empty array of
/// strings matching it; under any other value, an equal value of the same
/// type.
fn permits(ceiling: &Value, wanted: &Value) -> bool {
    match (ceiling, wanted) {
        (Value::Array(allowed), Value::Array(items)) => {
            !items.is_empty()
                && items
                    .iter()
                    .all(|item| allowed.iter().any(|allowed| permits_item(allowed, item)))
        }
        (Value::Array(_), _) => false,
        (Value::String(pattern), _) if pattern.contains(WILDCARD) => match wanted {
            Value::String(_) => permits_item(ceiling, wanted),
            Value::Array(items) => {
                !items.is_empty() && items.iter().all(|item| permits_item(ceiling, item))
            }
            _ => false,
        },
        _ => ceiling == wanted,
    }
}

/// Whether profile item `allowed` permits one declared string or scalar
/// `item`: equal, or a string matching its wildcard.
fn permits_item(allowed: &Value, item: &Value) -> bool {
    match (allowed, item) {
        (Value::String(pattern), Value::String(value)) => matches(pattern, value),
        _ => allowed == item,
    }
}

/// A declared string (or array item) that is one of the profile's wildcard
/// patterns itself (`*`, `TEAM.*`): a capability left unresolved.
fn unresolved<'a>(ceiling: &Value, wanted: &'a Value) -> Option<&'a str> {
    let patterns: Vec<&str> = match ceiling {
        Value::String(pattern) => vec![pattern.as_str()],
        Value::Array(items) => items.iter().filter_map(Value::as_string).collect(),
        _ => Vec::new(),
    };
    let declared: Vec<&str> = match wanted {
        Value::String(value) => vec![value.as_str()],
        Value::Array(items) => items.iter().filter_map(Value::as_string).collect(),
        _ => Vec::new(),
    };
    declared
        .into_iter()
        .find(|value| value.contains(WILDCARD) && patterns.iter().any(|pattern| pattern == value))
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
    fn types_must_agree() {
        for (key, value) in [
            // An array under a plain string.
            ("aps-environment", strings(&["development"])),
            // An empty array, even under a wildcard.
            ("com.apple.developer.icloud-services", strings(&[])),
            // A string under a boolean, a boolean that differs.
            (GET_TASK_ALLOW, text("true")),
            (GET_TASK_ALLOW, Value::Boolean(false)),
            // A boolean under a string.
            ("aps-environment", Value::Boolean(true)),
            // A string under an array.
            (
                "com.apple.developer.icloud-container-identifiers",
                text("iCloud.com.example.game"),
            ),
            // An array item the profile's array does not hold.
            (KEYCHAIN_GROUPS, strings(&["com.apple.other"])),
        ] {
            let error = sign(Some(&dictionary(&[(key, value)])))
                .unwrap_err()
                .to_string();
            assert!(error.contains("is not allowed"), "{key}: {error}");
        }
        // A string under a wildcard string, or an array matching it.
        for services in [text("CloudKit"), strings(&["CloudKit", "CloudDocuments"])] {
            let declared = dictionary(&[("com.apple.developer.icloud-services", services)]);
            assert!(sign(Some(&declared)).is_ok());
        }
    }

    #[test]
    fn a_profiles_wildcard_declared_as_is_is_refused() {
        for (key, value) in [
            ("com.apple.developer.icloud-services", text("*")),
            (
                "com.apple.developer.icloud-services",
                strings(&["CloudKit", "*"]),
            ),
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
