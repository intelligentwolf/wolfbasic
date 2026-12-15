/// Windows-1252 mapping for bytes `0x80..=0x9F` (Microsoft's ANSI extensions over ISO-8859-1).
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}',
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
];

/// Decodes raw bytes from a legacy VB6 file.
///
/// Valid UTF-8 (with optional UTF-8 BOM) is preserved as UTF-8; otherwise bytes are
/// decoded using the Windows-1252 code page.
pub fn decode_vb6_bytes(bytes: &[u8]) -> String {
    let trimmed = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(trimmed) {
        return s.replace("\r\n", "\n").replace('\r', "\n");
    }

    let mut out = String::with_capacity(trimmed.len());
    for &b in trimmed {
        let ch = match b {
            0x00..=0x7F => b as char,
            0x80..=0x9F => CP1252_HIGH[(b - 0x80) as usize],
            0xA0..=0xFF => char::from(b),
        };
        if ch != '\r' {
            out.push(ch);
        }
    }
    out
}
