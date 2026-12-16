//! How addresses, bytes and properties are written. Independent of the system, so it can be tested everywhere.
#![cfg_attr(not(windows), allow(dead_code, reason = "used by the Windows part"))]

/// Names of the bits of a characteristic, in the spelling of BlueZ, so that both tools say the same.
const PROPERTIES: [(u32, &str); 8] = [
    (0x01, "broadcast"),
    (0x02, "read"),
    (0x04, "write-without-response"),
    (0x08, "write"),
    (0x10, "notify"),
    (0x20, "indicate"),
    (0x40, "authenticated-signed-writes"),
    (0x80, "extended-properties"),
];

/// Characteristics of the Bluetooth standard that tell what a device is.
const STANDARD: [(u32, &str); 9] = [
    (0x2A00, "device name"),
    (0x2A01, "appearance"),
    (0x2A19, "battery"),
    (0x2A24, "model number"),
    (0x2A25, "serial number"),
    (0x2A26, "firmware"),
    (0x2A27, "hardware"),
    (0x2A28, "software"),
    (0x2A29, "manufacturer"),
];

/// Everything after the first 32 bits of an identifier that the Bluetooth standard assigned.
const STANDARD_TAIL: u128 = 0x0000_1000_8000_0080_5F9B_34FB;

pub fn parse_address(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split([':', '-']).collect();
    if parts.len() != 6 || parts.iter().any(|part| part.len() != 2) {
        return None;
    }
    parts.iter().try_fold(0, |address, part| {
        Some(address << 8 | u64::from(u8::from_str_radix(part, 16).ok()?))
    })
}

pub fn address(address: u64) -> String {
    address.to_be_bytes()[2..]
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The bytes as text, if they are nothing but printable characters.
pub fn readable(bytes: &[u8]) -> Option<String> {
    let end = bytes.iter().rposition(|byte| *byte != 0)? + 1;
    let text = &bytes[..end];
    text.iter()
        .all(|byte| (b' '..=b'~').contains(byte))
        .then(|| String::from_utf8_lossy(text).into_owned())
}

pub fn properties(bits: u32) -> Vec<&'static str> {
    PROPERTIES
        .iter()
        .filter(|(bit, _)| bits & bit != 0)
        .map(|(_, name)| *name)
        .collect()
}

pub fn uuid(value: u128) -> String {
    let digits = format!("{value:032x}");
    [
        &digits[..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..],
    ]
    .join("-")
}

pub fn standard(value: u128) -> Option<&'static str> {
    if value & ((1 << 96) - 1) != STANDARD_TAIL {
        return None;
    }
    STANDARD
        .iter()
        .find(|(short, _)| u128::from(*short) == value >> 96)
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_survive_both_ways() {
        assert_eq!(parse_address("02:00:00:00:00:0a"), Some(0x0200_0000_000A));
        assert_eq!(parse_address(" 02-00-00-00-00-0A "), Some(0x0200_0000_000A));
        assert_eq!(address(0x0200_0000_000A), "02:00:00:00:00:0A");
        for wrong in [
            "",
            "02:00",
            "02:00:00:00:00:0G",
            "0200000000:0A",
            "02:00:00:00:00:0A:0B",
            "+2:00:00:00:00:0A0",
        ] {
            assert_eq!(parse_address(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn values_are_shown_as_bytes_and_as_text_only_if_they_are_text() {
        assert_eq!(hex(&[1, 0x1E, 0xFF]), "01 1e ff");
        assert_eq!(readable(b"LB-30\0\0").as_deref(), Some("LB-30"));
        assert_eq!(readable(&[0x4C, 0x07]), None);
        assert_eq!(readable(&[0, 0]), None);
        assert_eq!(readable(&[]), None);
    }

    #[test]
    fn identifiers_and_properties_are_named() {
        let model = (0x2A24 << 96) | STANDARD_TAIL;
        assert_eq!(uuid(model), "00002a24-0000-1000-8000-00805f9b34fb");
        assert_eq!(standard(model), Some("model number"));
        assert_eq!(
            standard(model + 1),
            None,
            "only identifiers of the standard have a standard meaning"
        );
        assert_eq!(properties(0x02 | 0x10), ["read", "notify"]);
        assert_eq!(properties(0x04), ["write-without-response"]);
        assert!(properties(0).is_empty());
    }
}
