//! Small, fixed-layout ZIP STORE format. No extraction to user-provided paths.
use super::{Result, invalid};
pub(super) const NAMES: [&str; 6] = [
    "manifest.json",
    "appearance.json",
    "profiles.json",
    "library.json",
    "session.json",
    "README.txt",
];
pub(super) const LIMIT: usize = 10 * 1024 * 1024;
fn crc(data: &[u8]) -> u32 {
    let mut x = !0u32;
    for &b in data {
        x ^= u32::from(b);
        for _ in 0..8 {
            x = (x >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(x & 1));
        }
    }
    !x
}
fn word(buf: &mut Vec<u8>, n: u16) {
    buf.extend(n.to_le_bytes())
}
fn long(buf: &mut Vec<u8>, n: u32) {
    buf.extend(n.to_le_bytes())
}
pub(super) fn encode(root: &str, items: &[&[u8]]) -> Result<Vec<u8>> {
    if items.len() != NAMES.len()
        || items.iter().map(|b| b.len()).sum::<usize>() > LIMIT
        || root.len() > 100
    {
        return invalid();
    }
    let (mut out, mut central) = (vec![], vec![]);
    for (name, data) in NAMES.iter().zip(items) {
        let name = format!("{root}/{name}");
        let off = out.len() as u32;
        let checksum = crc(data);
        long(&mut out, 0x04034b50);
        long(&mut central, 0x02014b50);
        word(&mut central, 20);
        for b in [&mut out, &mut central] {
            for v in [20, 0, 0, 0, 33] {
                word(b, v)
            }
            for v in [checksum, data.len() as u32, data.len() as u32] {
                long(b, v)
            }
            word(b, name.len() as u16);
            word(b, 0);
        }
        for _ in 0..3 {
            word(&mut central, 0)
        }
        long(&mut central, 0);
        long(&mut central, off);
        central.extend(name.as_bytes());
        out.extend(name.as_bytes());
        out.extend(*data);
    }
    let pos = out.len() as u32;
    out.extend(&central);
    long(&mut out, 0x06054b50);
    long(&mut out, 0);
    for _ in 0..2 {
        word(&mut out, NAMES.len() as u16)
    }
    long(&mut out, central.len() as u32);
    long(&mut out, pos);
    word(&mut out, 0);
    if out.len() > LIMIT {
        return invalid();
    }
    Ok(out)
}
pub(super) fn decode(bytes: &[u8]) -> Result<Vec<&[u8]>> {
    if bytes.len() > LIMIT {
        return invalid();
    }
    let mut buf = bytes;
    let mut parts = vec![];
    let mut root = "";
    for expected in NAMES {
        let Some(h) = buf.get(..30) else {
            return invalid();
        };
        let size = u32::from_le_bytes(h[18..22].try_into().unwrap()) as usize;
        let n = u16::from_le_bytes([h[26], h[27]]) as usize;
        if size > LIMIT || n > 128 || 30 + n + size > buf.len() {
            return invalid();
        }
        let name =
            std::str::from_utf8(&buf[30..30 + n]).map_err(|_| "Имя файла ZIP".to_string())?;
        let Some((folder, leaf)) = name.split_once('/') else {
            return invalid();
        };
        if root.is_empty() {
            root = folder;
        }
        if leaf != expected
            || root != folder
            || !folder.starts_with("mayersttly-profile-")
            || !folder
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        {
            return invalid();
        }
        parts.push(&buf[30 + n..30 + n + size]);
        buf = &buf[30 + n + size..];
    }
    // Exact comparison verifies signatures, offsets, CRC, flags, method and
    // directory. Reject comments, extra documents, encrypted or compressed ZIPs.
    if encode(root, &parts)? != bytes {
        return invalid();
    }
    Ok(parts)
}
