//! The resource pack of the images. Every PNG of
//! `images/` is one glyph of the font `tabasco:img`: a character of the
//! private use area, given in the order of the names, `height` from the file
//! and `ascent` one less. The files go into the pack as they are.

mod png;
pub mod zip;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use sha1::{Digest, Sha1};

use crate::text::rules;

/// The font of the glyphs.
pub const FONT: &str = "tabasco:img";
/// The longest side of an image, in pixels.
pub const MAX_PX: u32 = 256;
/// A line of text is this tall; a taller image reaches into the lines around it.
const LINE_PX: u32 = 9;
/// One glyph per character of U+E000–U+F8FF.
const MAX_IMAGES: usize = 6400;

/// A built pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    /// The files by their paths in the pack, in the order of the archive.
    pub files: Vec<(String, Vec<u8>)>,
    /// The archive of the files: `pack/tabasco.zip`.
    pub archive: Vec<u8>,
    /// The SHA-1 of the archive in hex, for `pumpkin.toml`.
    pub sha1: String,
    /// Images taller than a line of text, by file.
    pub warnings: Vec<String>,
}

/// The markup of a glyph: its character in the font of the pack, white, so
/// that the image keeps its own colors.
pub(crate) fn glyph_markup(glyph: char) -> String {
    format!("<font:{FONT}><white>{glyph}</white></font>")
}

/// The character of each image by its name: U+E000 for the first name in
/// order, then the next ones, at most 6400.
pub fn glyphs<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, char> {
    let names: BTreeSet<&str> = names.into_iter().collect();
    names.into_iter().map(String::from).zip('\u{E000}'..='\u{F8FF}').collect()
}

/// The pack of `images` (the name of each file without `.png`, and its
/// bytes), or what is wrong with them, each with its file.
pub fn build(images: &BTreeMap<String, Vec<u8>>) -> Result<Pack, Vec<String>> {
    let (mut errors, mut warnings, mut providers, mut textures) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    if images.len() > MAX_IMAGES {
        errors.push(format!("images/ holds {} images; a pack takes at most {MAX_IMAGES}", images.len()));
    }
    for ((name, png), (_, glyph)) in images.iter().zip(glyphs(images.keys().map(String::as_str))) {
        let file = format!("images/{name}.png");
        // A texture is an identifier, like a font.
        if !rules::font_ok(&format!("{FONT}/{name}")) {
            errors.push(format!("{file}: a name takes only lower case letters, digits and _ . -"));
            continue;
        }
        let (width, height) = match png::rgba_size(png) {
            Ok(size) => size,
            Err(why) => {
                errors.push(format!("{file} {why}"));
                continue;
            }
        };
        if width > MAX_PX || height > MAX_PX {
            errors.push(format!("{file} is {width}×{height} px; an image takes at most {MAX_PX} px each way"));
            continue;
        }
        if height > LINE_PX {
            warnings.push(format!("{file} is {height} px tall and reaches into the lines around it ({LINE_PX} px)"));
        }
        let texture = format!("{FONT}/{name}.png");
        providers.push(json!({
            "type": "bitmap",
            "file": texture,
            "height": height,
            "ascent": height.saturating_sub(1),
            "chars": [glyph.to_string()],
        }));
        textures.push((format!("assets/tabasco/textures/img/{name}.png"), png.clone()));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mcmeta = json!({ "pack": { "description": "TabascoUI images", "min_format": 88, "max_format": [97, 1] } });
    let font = json!({ "providers": providers });
    let mut files = vec![
        ("pack.mcmeta".to_string(), serde_json::to_vec(&mcmeta).unwrap_or_default()),
        ("assets/tabasco/font/img.json".to_string(), serde_json::to_vec(&font).unwrap_or_default()),
    ];
    files.extend(textures);
    let archive = zip::stored(&files);
    let sha1 = Sha1::digest(&archive).iter().map(|b| format!("{b:02x}")).collect();
    Ok(Pack { files, archive, sha1, warnings })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Value, json};
    use sha1::{Digest, Sha1};

    use super::png::header;
    use super::*;

    fn images(list: &[(&str, Vec<u8>)]) -> BTreeMap<String, Vec<u8>> {
        list.iter().map(|(name, png)| (name.to_string(), png.clone())).collect()
    }

    fn file<'a>(pack: &'a Pack, path: &str) -> &'a [u8] {
        pack.files.iter().find(|(p, _)| p == path).map(|(_, bytes)| bytes.as_slice()).expect(path)
    }

    #[test]
    fn sha1_is_the_sha1_of_the_archive() {
        let pack = build(&images(&[("coin", header(8, 8, 6))])).expect("a pack");
        assert_eq!(pack.sha1, format!("{:x}", Sha1::digest(&pack.archive)));
        assert_eq!(pack.sha1.len(), 40);
    }

    #[test]
    fn image_over_256_px_is_refused() {
        assert!(build(&images(&[("big", header(256, 256, 6))])).is_ok());
        for (width, height) in [(257, 8), (8, 257)] {
            let refused = build(&images(&[("big", header(width, height, 6)), ("ok", header(8, 8, 6))]));
            let refused = refused.expect_err("too big");
            assert_eq!(refused.len(), 1, "{refused:?}");
            assert!(refused.iter().all(|e| e.starts_with("images/big.png ") && e.contains("256")), "{refused:?}");
        }
    }

    #[test]
    fn same_images_give_the_same_archive() {
        let list = [("coin", header(8, 8, 6)), ("logo", header(32, 12, 6))];
        let one = build(&images(&list)).expect("a pack");
        let two = build(&images(&list)).expect("a pack");
        assert_eq!(one, two);
        let other = build(&images(&list[..1])).expect("a pack");
        assert_ne!(one.sha1, other.sha1);
    }

    /// The files of the pack, one glyph per image in the
    /// order of the names, and the names a client takes.
    #[test]
    fn font_has_one_glyph_per_image() {
        let pack = build(&images(&[("logo", header(32, 12, 6)), ("coin", header(8, 8, 6))])).expect("a pack");
        let paths: Vec<&str> = pack.files.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "pack.mcmeta",
                "assets/tabasco/font/img.json",
                "assets/tabasco/textures/img/coin.png",
                "assets/tabasco/textures/img/logo.png",
            ]
        );
        let json = |path: &str| serde_json::from_slice::<Value>(file(&pack, path)).expect(path);
        assert_eq!(json("pack.mcmeta")["pack"]["min_format"], json!(88));
        assert_eq!(json("pack.mcmeta")["pack"]["max_format"], json!([97, 1]));
        assert_eq!(
            json("assets/tabasco/font/img.json"),
            json!({ "providers": [
                { "type": "bitmap", "file": "tabasco:img/coin.png", "height": 8, "ascent": 7, "chars": ["\u{E000}"] },
                { "type": "bitmap", "file": "tabasco:img/logo.png", "height": 12, "ascent": 11, "chars": ["\u{E001}"] },
            ]})
        );
        assert_eq!(file(&pack, "assets/tabasco/textures/img/logo.png"), header(32, 12, 6));
        assert_eq!(pack.warnings.len(), 1, "{:?}", pack.warnings);
        assert!(pack.warnings.iter().all(|w| w.starts_with("images/logo.png ") && w.contains("12 px")));
        assert_eq!(glyphs(["logo", "coin"]), [("coin".into(), '\u{E000}'), ("logo".into(), '\u{E001}')].into());
        let refused = build(&images(&[("Coin", header(8, 8, 6)), ("my coin", header(8, 8, 6))])).expect_err("names");
        assert_eq!(refused.len(), 2, "{refused:?}");
    }
}
