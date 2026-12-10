//! A ZIP archive of stored files, without compression. The same files give
//! the same bytes: every entry has the time 1980-01-01 00:00 and no extra
//! field. Sizes and offsets have 32 bits and the count 16, far more than a
//! pack of at most 6400 images of 256 px needs.

/// The polynomial of the CRC-32 of ZIP (IEEE 802.3), reflected.
const POLYNOMIAL: u32 = 0xEDB8_8320;
/// Version 1.0 of the format: stored files, no folders.
const VERSION: u16 = 10;
/// 1980-01-01 in the date field of a header.
const DATE: u16 = (1 << 5) | 1;

/// The CRC-32 of ZIP, bit by bit.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ POLYNOMIAL } else { crc >> 1 };
        }
    }
    !crc
}

/// The fields from "version needed" to "extra field length": the local and
/// the central header of an entry hold the same.
fn fields(crc: u32, size: u32, name: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(26);
    out.extend(VERSION.to_le_bytes());
    // Flags, method 0 (stored), time 00:00.
    out.extend([0; 6]);
    out.extend(DATE.to_le_bytes());
    out.extend(crc.to_le_bytes());
    // Compressed and real size: the same when stored.
    out.extend(size.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend((name.len() as u16).to_le_bytes());
    // No extra field.
    out.extend([0; 2]);
    out
}

/// The archive of `files` (path, bytes), in their order.
pub fn stored(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (path, data) in files {
        let offset = out.len() as u32;
        let fields = fields(crc32(data), data.len() as u32, path.as_bytes());
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(&fields);
        out.extend(path.as_bytes());
        out.extend(data);
        directory.extend(0x0201_4b50u32.to_le_bytes());
        // Made by version 1.0 on MS-DOS: no file attributes.
        directory.extend(VERSION.to_le_bytes());
        directory.extend(&fields);
        // No comment, disk 0, no attributes.
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(path.as_bytes());
    }
    let (start, size, count) = (out.len() as u32, directory.len() as u32, files.len() as u16);
    out.extend(directory);
    out.extend(0x0605_4b50u32.to_le_bytes());
    // Disk 0, the directory on disk 0.
    out.extend([0; 4]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(start.to_le_bytes());
    // No comment.
    out.extend([0; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], at: usize) -> usize {
        usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    /// The entries of an archive through its central directory: the name, the
    /// CRC of the directory, and the data after the local header, which has to
    /// say the same.
    pub(crate) fn entries(archive: &[u8]) -> Vec<(String, u32, Vec<u8>)> {
        let end = archive.len() - 22;
        assert_eq!(u32_at(archive, end), 0x0605_4b50, "the end of the central directory");
        let count = u16_at(archive, end + 10);
        assert_eq!(count, u16_at(archive, end + 8), "one disk");
        let mut at = u32_at(archive, end + 16) as usize;
        assert_eq!(at + u32_at(archive, end + 12) as usize, end, "the directory ends where the end record starts");
        let mut out = Vec::new();
        for _ in 0..count {
            assert_eq!(u32_at(archive, at), 0x0201_4b50, "a central header");
            assert_eq!(u16_at(archive, at + 10), 0, "stored");
            let (crc, size) = (u32_at(archive, at + 16), u32_at(archive, at + 20) as usize);
            assert_eq!(size, u32_at(archive, at + 24) as usize, "stored: the size stays");
            let name_len = u16_at(archive, at + 28);
            let name = String::from_utf8(archive[at + 46..at + 46 + name_len].to_vec()).expect("a name");
            let local = u32_at(archive, at + 42) as usize;
            assert_eq!(u32_at(archive, local), 0x0403_4b50, "a local header");
            assert_eq!(archive[local + 4..local + 30], archive[at + 6..at + 32], "both headers say the same");
            let data = local + 30 + u16_at(archive, local + 26) + u16_at(archive, local + 28);
            out.push((name, crc, archive[data..data + size].to_vec()));
            at += 46 + name_len + u16_at(archive, at + 30) + u16_at(archive, at + 32);
        }
        out
    }

    #[test]
    fn crc32_of_123456789_is_cbf43926() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn archive_lists_every_file_with_a_valid_checksum() {
        let files = vec![
            ("pack.mcmeta".to_string(), b"{}".to_vec()),
            ("empty".to_string(), Vec::new()),
            ("assets/a/textures/b.png".to_string(), (0..=255).collect()),
        ];
        let got = entries(&stored(&files));
        assert_eq!(got.iter().map(|(name, _, data)| (name.clone(), data.clone())).collect::<Vec<_>>(), files);
        for (name, crc, data) in &got {
            assert_eq!(*crc, crc32(data), "{name}");
        }
    }
}
