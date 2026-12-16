//! The Candela packets: bytes in, meaning out. No sockets, no time, no ScreenGlow types.

/// Where bars listen.
pub const PORT: u16 = 7414;
/// The bar ends a session by itself after this much silence (rule 2).
pub const LEASE_MS: u64 = 3000;
/// The bar shows its own program after this much time without a frame (rule 5).
pub const OWN_PROGRAM_MS: u64 = 2000;
/// Frames the bar can hold (rule 4).
pub const FRAME_BUFFERS: usize = 2;

const MAGIC: [u8; 2] = *b"CN";
const HEADER: usize = 10;
const CHECKSUM: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Search,
    Here {
        serial: String,
        points: u16,
    },
    Open,
    Opened {
        points: u16,
        rate: u8,
        on: bool,
    },
    Busy,
    /// Colors in the order of the wire.
    Frame(Vec<u8>),
    Taken {
        free: u8,
    },
    Power(bool),
    State {
        points: u16,
        on: bool,
    },
    Keep,
    Close,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub token: u32,
    pub sequence: u16,
    pub message: Message,
}

/// The bar expects green first.
pub fn wire_colors(colors: &[[u8; 3]]) -> Vec<u8> {
    colors.iter().flat_map(|[red, green, blue]| [*green, *red, *blue]).collect()
}

fn fletcher16(bytes: &[u8]) -> [u8; 2] {
    let (mut low, mut high) = (0_u16, 0_u16);
    for byte in bytes {
        low = (low + u16::from(*byte)) % 255;
        high = (high + low) % 255;
    }
    // Both are below 255.
    [low.to_le_bytes()[0], high.to_le_bytes()[0]]
}

impl Packet {
    pub fn new(token: u32, sequence: u16, message: Message) -> Self {
        Self { token, sequence, message }
    }

    pub fn encode(&self) -> Vec<u8> {
        let (kind, body) = match &self.message {
            Message::Search => (1, Vec::new()),
            Message::Here { serial, points } => (2, [serial.as_bytes(), &points.to_be_bytes()].concat()),
            Message::Open => (3, Vec::new()),
            Message::Opened { points, rate, on } => {
                (4, [points.to_be_bytes().as_slice(), &[*rate, u8::from(*on)]].concat())
            }
            Message::Busy => (5, Vec::new()),
            Message::Frame(colors) => (6, colors.clone()),
            Message::Taken { free } => (7, vec![*free]),
            Message::Power(on) => (8, vec![u8::from(*on)]),
            Message::State { points, on } => (9, [points.to_be_bytes().as_slice(), &[u8::from(*on)]].concat()),
            Message::Keep => (10, Vec::new()),
            Message::Close => (11, Vec::new()),
            Message::Closed => (12, Vec::new()),
        };
        let mut bytes = Vec::with_capacity(HEADER + body.len() + CHECKSUM);
        bytes.extend(MAGIC);
        bytes.extend([kind, 0]);
        bytes.extend(self.token.to_be_bytes());
        bytes.extend(self.sequence.to_be_bytes());
        bytes.extend(body);
        bytes.extend(fletcher16(&bytes));
        bytes
    }

    /// `None` for anything that is not a complete, undamaged packet of a known kind. What arrives from a
    /// network is never trusted, so nothing here can panic.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (content, checksum) = bytes.split_at_checked(bytes.len().checked_sub(CHECKSUM)?)?;
        let (header, body) = content.split_at_checked(HEADER)?;
        if header[..2] != MAGIC || fletcher16(content) != checksum {
            return None;
        }
        let flag = |byte: u8| (byte < 2).then_some(byte == 1);
        let message = match (header[2], body) {
            (1, []) => Message::Search,
            (2, [serial @ .., high, low]) if serial.len() == 8 && serial.is_ascii() => Message::Here {
                serial: String::from_utf8_lossy(serial).into_owned(),
                points: u16::from_be_bytes([*high, *low]),
            },
            (3, []) => Message::Open,
            (4, [high, low, rate, on]) => {
                Message::Opened { points: u16::from_be_bytes([*high, *low]), rate: *rate, on: flag(*on)? }
            }
            (5, []) => Message::Busy,
            (6, colors) if colors.len() % 3 == 0 => Message::Frame(colors.to_vec()),
            (7, [free]) => Message::Taken { free: *free },
            (8, [on]) => Message::Power(flag(*on)?),
            (9, [high, low, on]) => Message::State { points: u16::from_be_bytes([*high, *low]), on: flag(*on)? },
            (10, []) => Message::Keep,
            (11, []) => Message::Close,
            (12, []) => Message::Closed,
            _ => return None,
        };
        Some(Self {
            token: u32::from_be_bytes(header[4..8].try_into().ok()?),
            sequence: u16::from_be_bytes(header[8..10].try_into().ok()?),
            message,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples of PROTOCOL.md, written down before the code. With real hardware these are bytes captured
    /// from the original software, never bytes your own encoder produced.
    #[test]
    fn the_documented_packets_are_encoded_exactly() {
        let open = Packet::new(0x0102_0304, 5, Message::Open);
        assert_eq!(open.encode(), [0x43, 0x4E, 3, 0, 1, 2, 3, 4, 0, 5, 0xA3, 0xA6]);
        let frame = Packet::new(0x0102_0304, 5, Message::Frame(wire_colors(&[[10, 20, 30]])));
        assert_eq!(frame.encode(), [0x43, 0x4E, 6, 0, 1, 2, 3, 4, 0, 5, 0x14, 0x0A, 0x1E, 0xE2, 0x21]);
    }

    #[test]
    fn every_message_survives_the_wire() {
        for message in [
            Message::Search,
            Message::Here { serial: "CN00BEEF".into(), points: 30 },
            Message::Open,
            Message::Opened { points: 256, rate: 40, on: true },
            Message::Busy,
            Message::Frame(vec![1, 2, 3, 4, 5, 6]),
            Message::Taken { free: 1 },
            Message::Power(true),
            Message::State { points: 7, on: false },
            Message::Keep,
            Message::Close,
            Message::Closed,
        ] {
            let packet = Packet::new(0xDEAD_BEEF, 0xFFFF, message);
            assert_eq!(Packet::decode(&packet.encode()), Some(packet));
        }
    }

    #[test]
    fn damaged_and_foreign_datagrams_are_ignored() {
        let good = Packet::new(7, 1, Message::State { points: 30, on: true }).encode();
        for length in 0..good.len() {
            assert_eq!(Packet::decode(&good[..length]), None, "cut to {length} bytes");
        }
        for position in 0..good.len() {
            let mut bad = good.clone();
            bad[position] ^= 0x10;
            assert_eq!(Packet::decode(&bad), None, "bit flipped in byte {position}");
        }
        assert_eq!(Packet::decode(b"GET / HTTP/1.1\r\n\r\n"), None);
    }
}
