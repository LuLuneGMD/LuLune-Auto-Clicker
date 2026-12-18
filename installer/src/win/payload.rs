//! The application carried by the installer.
//!
//! Layout written by `scripts/package-win.mjs`:
//! `b"RCPAYLD1"`, size (u64 LE), CRC-32 (u32 LE), then the executable
//! compressed with Brotli.

use std::io::{Read, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"RCPAYLD1";
const HEADER: usize = 8 + 8 + 4;

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

pub fn available() -> bool {
    PAYLOAD.len() > HEADER && &PAYLOAD[..8] == MAGIC
}

/// Size of the installed executable, in bytes.
pub fn size() -> u64 {
    if !available() {
        return 0;
    }
    u64::from_le_bytes(PAYLOAD[8..16].try_into().unwrap())
}

fn expected_crc() -> u32 {
    u32::from_le_bytes(PAYLOAD[16..20].try_into().unwrap())
}

/// Decompresses the app to `to`, reporting progress from 0 to 1.
pub fn extract(to: &Path, progress: &mut dyn FnMut(f32)) -> Result<(), String> {
    if !available() {
        return Err("no application inside this installer".into());
    }
    let total = size().max(1);
    let mut reader = brotli_decompressor::Decompressor::new(&PAYLOAD[HEADER..], 64 * 1024);
    let file = std::fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut out = std::io::BufWriter::with_capacity(256 * 1024, file);
    let mut buf = vec![0u8; 256 * 1024];
    let mut written = 0u64;
    let mut crc = Crc32::new();
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("damaged installer: {e}"))?;
        if n == 0 {
            break;
        }
        crc.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", to.display()))?;
        written += n as u64;
        progress((written as f64 / total as f64).min(1.0) as f32);
    }
    out.flush().map_err(|e| format!("{}: {e}", to.display()))?;
    drop(out);
    if written != size() || crc.finish() != expected_crc() {
        let _ = std::fs::remove_file(to);
        return Err("damaged installer: the application does not match its checksum".into());
    }
    Ok(())
}

/// CRC-32 (IEEE), the same as zlib's.
pub struct Crc32(u32);

const TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

impl Crc32 {
    pub fn new() -> Self {
        Crc32(0xFFFF_FFFF)
    }

    pub fn update(&mut self, data: &[u8]) {
        let mut c = self.0;
        for &b in data {
            c = TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
        self.0 = c;
    }

    pub fn finish(&self) -> u32 {
        self.0 ^ 0xFFFF_FFFF
    }
}

#[cfg(test)]
mod tests {
    use super::Crc32;

    #[test]
    fn crc_matches_zlib() {
        let mut c = Crc32::new();
        c.update(b"123456789");
        assert_eq!(c.finish(), 0xCBF4_3926);
    }
}
