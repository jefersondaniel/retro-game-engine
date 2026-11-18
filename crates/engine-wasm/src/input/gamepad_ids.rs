//! The USB vendor and product a browser writes into `Gamepad.id`.
//!
//! `Gamepad.id` is free-form text, and each engine writes the ids its own way:
//!
//! - Chromium: `Name (Vendor: 0ca3 Product: 0024)`, or
//!   `Name (STANDARD GAMEPAD Vendor: 054c Product: 09cc)` for a pad it remaps.
//!   XInput pads get no ids (`Xbox 360 Controller (XInput STANDARD GAMEPAD)`).
//! - Firefox: `0ca3-0024-Name`.
//! - WebKit (Safari): `ca3-24-Name`, the same without leading zeroes.
//!
//! An id in neither form gives no ids, and the pad has no known layout. The
//! id is read once, when its pad connects (`gamepad.rs`), never per frame:
//! reading it from the browser makes a new string.

use std::fmt;

/// A pad's USB vendor and product. Ordered by vendor, then product, as the
/// known-pad tables are sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct DeviceIds {
    pub(super) vendor: u16,
    pub(super) product: u16,
}

/// A USB id is at most four hexadecimal digits.
const MAX_ID_DIGITS: usize = 4;

const CHROMIUM_VENDOR: &str = "Vendor: ";
const CHROMIUM_PRODUCT: &str = " Product: ";
/// What separates the ids and the name in Firefox's and WebKit's form.
const DASH: char = '-';

impl DeviceIds {
    /// The ids in a `Gamepad.id`, in any of the forms above.
    pub(super) fn from_gamepad_id(id: &str) -> Option<Self> {
        Self::from_chromium_id(id).or_else(|| Self::from_dashed_id(id))
    }

    /// `… (Vendor: xxxx Product: xxxx)`, from the last `Vendor: ` on, so a
    /// name that happens to contain the word comes first and is skipped.
    fn from_chromium_id(id: &str) -> Option<Self> {
        let start = id.rfind(CHROMIUM_VENDOR)? + CHROMIUM_VENDOR.len();
        let (vendor, rest) = leading_hex(&id[start..])?;
        let (product, rest) = leading_hex(rest.strip_prefix(CHROMIUM_PRODUCT)?)?;
        rest.starts_with(')').then_some(Self { vendor, product })
    }

    /// `xxxx-xxxx-Name`, with or without leading zeroes.
    fn from_dashed_id(id: &str) -> Option<Self> {
        let (vendor, rest) = leading_hex(id)?;
        let (product, rest) = leading_hex(rest.strip_prefix(DASH)?)?;
        rest.starts_with(DASH).then_some(Self { vendor, product })
    }
}

impl fmt::Display for DeviceIds {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:04x}:{:04x}", self.vendor, self.product)
    }
}

/// One to four hexadecimal digits at the start of `text`, and what follows.
fn leading_hex(text: &str) -> Option<(u16, &str)> {
    let digits = text
        .bytes()
        .take(MAX_ID_DIGITS + 1)
        .take_while(u8::is_ascii_hexdigit)
        .count();
    if digits == 0 || digits > MAX_ID_DIGITS {
        return None;
    }
    let value = u16::from_str_radix(&text[..digits], 16).ok()?;
    Some((value, &text[digits..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEGA_PAD: DeviceIds = DeviceIds {
        vendor: 0x0ca3,
        product: 0x0024,
    };

    #[test]
    fn chromium_writes_the_ids_in_parentheses() {
        assert_eq!(
            DeviceIds::from_gamepad_id("6B controller (Vendor: 0ca3 Product: 0024)"),
            Some(SEGA_PAD)
        );
        assert_eq!(
            DeviceIds::from_gamepad_id(
                "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)"
            ),
            Some(DeviceIds {
                vendor: 0x054c,
                product: 0x09cc
            })
        );
    }

    #[test]
    fn firefox_and_webkit_write_the_ids_first() {
        assert_eq!(
            DeviceIds::from_gamepad_id("0ca3-0024-6B controller"),
            Some(SEGA_PAD)
        );
        assert_eq!(
            DeviceIds::from_gamepad_id("ca3-24-6B controller"),
            Some(SEGA_PAD),
            "WebKit drops leading zeroes"
        );
    }

    #[test]
    fn an_id_without_ids_gives_none() {
        for id in [
            "Xbox 360 Controller (XInput STANDARD GAMEPAD)",
            "",
            "Generic USB Joystick",
            "12345-0024-too many digits",
            "0ca3-0024",
            "-0ca3-0024-Name",
            "Pad (Vendor: 0ca3)",
            "Pad (Vendor: 0ca3 Product: 0024",
            "+ca3-24-Name",
        ] {
            assert_eq!(DeviceIds::from_gamepad_id(id), None, "{id:?}");
        }
    }

    #[test]
    fn ids_print_as_vendor_and_product() {
        assert_eq!(SEGA_PAD.to_string(), "0ca3:0024");
    }
}
