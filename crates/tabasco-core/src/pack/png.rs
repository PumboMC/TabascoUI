//! What the pack reads from a PNG file: the size and the color type in its
//! header (the chunk IHDR, always the first). The pixels stay as they are;
//! the client decodes them.

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Color type 6: red, green, blue and alpha.
const RGBA: u8 = 6;
const NO_PNG: &str = "is no PNG file";

/// The width and height of an RGBA PNG, or what is wrong with it.
pub fn rgba_size(bytes: &[u8]) -> Result<(u32, u32), String> {
    let number = |at: usize| bytes.get(at..at + 4).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(u32::from_be_bytes);
    let png = bytes.starts_with(SIGNATURE) && bytes.get(12..16) == Some(b"IHDR".as_slice());
    let (true, Some(width @ 1..), Some(height @ 1..), Some(&color)) = (png, number(16), number(20), bytes.get(25))
    else {
        return Err(NO_PNG.into());
    };
    if color != RGBA {
        return Err(format!("is not RGBA (PNG color type {color}); save it with an alpha channel"));
    }
    Ok((width, height))
}

/// The header of a PNG file of `width` × `height` in `color_type`: all the
/// pack reads of it.
#[cfg(test)]
pub(crate) fn header(width: u32, height: u32, color_type: u8) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    out.extend(13u32.to_be_bytes());
    out.extend(b"IHDR");
    out.extend(width.to_be_bytes());
    out.extend(height.to_be_bytes());
    // Bit depth 8, the color type, compression, filter, no interlace.
    out.extend([8, color_type, 0, 0, 0]);
    // The CRC of the chunk; nothing reads it.
    out.extend([0; 4]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_that_is_not_rgba_is_refused() {
        assert_eq!(rgba_size(&header(16, 8, 6)), Ok((16, 8)));
        // Grey, RGB, a palette, grey with alpha.
        for color_type in [0, 2, 3, 4] {
            let refused = rgba_size(&header(16, 8, color_type)).expect_err("not RGBA");
            assert!(refused.contains("RGBA"), "{refused}");
        }
        assert!(rgba_size(b"GIF89a\x10\x00\x08\x00").is_err());
        assert!(rgba_size(&header(16, 8, 6)[..24]).is_err(), "a file cut short");
        assert!(rgba_size(&header(0, 8, 6)).is_err(), "no pixels");
        // The pack names the file.
        let images = [("logo".to_string(), header(16, 8, 2))].into();
        let refused = super::super::build(&images, &std::collections::BTreeMap::new()).expect_err("refused");
        assert!(refused.iter().any(|e| e.starts_with("images/logo.png ") && e.contains("RGBA")), "{refused:?}");
    }
}
