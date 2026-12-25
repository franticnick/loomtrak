//! Text in legacy tracker files: the fixed-size, NUL-padded name fields that
//! DOS trackers write in code page 437 (XM, S3M, IT) and Amiga ProTracker
//! writes in ISO-8859-1 (MOD). Decoding keeps accented names readable and
//! encoding writes them back, so loading and saving a module no longer turns
//! every non-ASCII character into a permanent `?`.

/// Character set of a module format's name fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameCharset {
    /// DOS code page 437 (FastTracker II XM, Scream Tracker 3, Impulse Tracker).
    Cp437,
    /// ISO-8859-1 (Amiga ProTracker MOD).
    Latin1,
}

/// CP437 characters for bytes 0x80..=0xFF.
const CP437_HIGH: [char; 128] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', 'É', 'æ', 'Æ',
    'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ', 'á', 'í', 'ó', 'ú', 'ñ', 'Ñ',
    'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»', '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕',
    '╣', '║', '╗', '╝', '╜', '╛', '┐', '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦',
    '╠', '═', '╬', '╧', '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐',
    '▀', 'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩', '≡', '±',
    '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{00A0}',
];

impl NameCharset {
    fn decode_byte(self, b: u8) -> char {
        match self {
            NameCharset::Cp437 => CP437_HIGH[usize::from(b - 0x80)],
            NameCharset::Latin1 => b as char,
        }
    }

    /// Byte for a non-ASCII character in this charset, if it has one.
    fn encode_char(self, c: char) -> Option<u8> {
        match self {
            NameCharset::Cp437 => CP437_HIGH
                .iter()
                .position(|&t| t == c)
                .map(|i| i as u8 + 0x80),
            // U+00A0..=U+00FF map straight onto their byte values.
            NameCharset::Latin1 => ((c as u32) >= 0xA0 && (c as u32) <= 0xFF).then_some(c as u8),
        }
    }
}

/// Decode a fixed-size, NUL-padded tracker name. Tabs become spaces and other
/// control characters are dropped; trailing spaces are trimmed.
pub fn decode_name(bytes: &[u8], charset: NameCharset) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut s = String::with_capacity(end);
    for &b in &bytes[..end] {
        let c = match b {
            0x20..=0x7E => b as char,
            b'\t' => ' ',
            0x80..=0xFF => charset.decode_byte(b),
            _ => continue,
        };
        // Latin-1's C1 range (0x80..=0x9F) has no glyphs either.
        if c.is_control() {
            continue;
        }
        s.push(c);
    }
    s.trim_end().to_string()
}

/// Encode a name into exactly `len` bytes, padding with `pad`. Characters the
/// charset cannot represent become `?` instead of being lost silently later.
pub fn encode_name(s: &str, len: usize, pad: u8, charset: NameCharset) -> Vec<u8> {
    let mut out = vec![pad; len];
    for (i, ch) in s.chars().take(len).enumerate() {
        out[i] = match ch {
            ' '..='~' => ch as u8,
            '\t' => b' ',
            _ => charset.encode_char(ch).unwrap_or(b'?'),
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp437_names_round_trip_and_fall_back_to_question_mark() {
        let bytes = [0x82, b'l', 0x82, b'v', b'e', 0, 0, 0];
        assert_eq!(decode_name(&bytes, NameCharset::Cp437), "éléve");
        let out = encode_name("éléve", 8, 0, NameCharset::Cp437);
        assert_eq!(out, [0x82, b'l', 0x82, b'v', b'e', 0, 0, 0]);
        // Box-drawing and Greek glyphs are representable too.
        assert_eq!(decode_name(&[0xB0, 0xE1], NameCharset::Cp437), "░ß");
        assert_eq!(encode_name("░ß", 2, 0, NameCharset::Cp437), [0xB0, 0xE1]);
        // Characters outside CP437 become '?', never a mangled byte.
        assert_eq!(encode_name("日本", 2, 0, NameCharset::Cp437), b"??");
        // Space padding (FT2 song and tracker names).
        assert_eq!(encode_name("ab", 4, b' ', NameCharset::Cp437), b"ab  ");
        // Tabs and control characters.
        assert_eq!(
            decode_name(&[b'a', b'\t', 0x01, b'b'], NameCharset::Cp437),
            "a b"
        );
        assert_eq!(encode_name("a\tb", 3, 0, NameCharset::Cp437), b"a b");
    }

    #[test]
    fn latin1_names_round_trip() {
        assert_eq!(decode_name(b"C\xE9line", NameCharset::Latin1), "Céline");
        assert_eq!(decode_name(b"C\xE9line", NameCharset::Cp437), "CΘline");
        assert_eq!(
            encode_name("Céline", 6, 0, NameCharset::Latin1),
            b"C\xE9line"
        );
        // Latin-1 has no box-drawing characters.
        assert_eq!(encode_name("░", 1, 0, NameCharset::Latin1), b"?");
        assert_eq!(decode_name(b"x\x85y", NameCharset::Latin1), "xy");
    }

    #[test]
    fn cp437_table_covers_every_high_byte_once() {
        let mut seen = std::collections::HashSet::new();
        for &c in &CP437_HIGH {
            assert!(seen.insert(c), "duplicate CP437 glyph {c:?}");
        }
        // A few well-known positions of the DOS code page.
        assert_eq!(CP437_HIGH[0xFF - 0x80], '\u{00A0}');
        assert_eq!(CP437_HIGH[0xB0 - 0x80], '░');
        assert_eq!(CP437_HIGH[0xE9 - 0x80], 'Θ');
    }
}
