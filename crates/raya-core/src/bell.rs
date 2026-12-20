//! Telling a real terminal bell from a BEL that only ends an escape string.

/// Finds real terminal bells in a stream of output. A BEL that only ends an escape string
/// (a window title, `ESC ] 0 ; … BEL`, which Gemini CLI and OpenCode print all the time) is
/// not the agent calling for attention.
#[derive(Default)]
pub struct BellScan {
    /// 0: plain text, 1: after ESC, 2: inside an OSC/DCS/APC/PM/SOS string, 3: ESC inside one.
    state: u8,
}

impl BellScan {
    pub fn feed(&mut self, bytes: &[u8]) -> bool {
        let mut bell = false;
        for &b in bytes {
            self.state = match (self.state, b) {
                (0, 0x07) => {
                    bell = true;
                    0
                }
                (0, 0x1b) => 1,
                (0, _) => 0,
                (1, b']' | b'P' | b'^' | b'_' | b'X') => 2,
                (1, 0x1b) => 1,
                (1, _) => 0,
                (2, 0x07 | 0x18 | 0x1a) => 0,
                (2, 0x1b) => 3,
                (2, _) => 2,
                (3, 0x1b) => 3,
                (3, b'\\') => 0,
                (_, _) => 2,
            };
        }
        bell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_bells_count() {
        let mut s = BellScan::default();
        assert!(s.feed(b"done\x07"));
        // A window title ends in BEL: not a bell. Nor one split across two reads.
        assert!(!s.feed(b"\x1b]0;\xe2\x97\x87 Ready\x07"));
        assert!(!s.feed(b"\x1b]2;work"));
        assert!(!s.feed(b"ing\x07 text"));
        // Ended the other way (ESC \\), then a real bell.
        assert!(s.feed(b"\x1b]8;;http://x\x1b\\link\x07"));
        // Colours and cursor moves are not strings.
        assert!(s.feed(b"\x1b[31mred\x1b[0m\x07"));
        assert!(!s.feed(b"\x1bP1$r0m\x1b\\ plain"));
    }
}
