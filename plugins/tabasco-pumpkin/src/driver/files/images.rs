//! The images of `images/`, the character each one keeps in
//! `pack/glyphs.json`, and the pack `/ui pack` writes from them.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use tabasco_core::api::config::Problem;
use tabasco_core::pack::{self, Pack};

use super::{IMAGES, write};

/// The pack of `/ui pack`, and the same files loose for a pack of the server's own.
pub const PACK: &str = "pack/tabasco.zip";
const PACK_FILES: &str = "pack/files";
/// The character of every image, `{"coin": "E000"}`.
pub const GLYPHS: &str = "pack/glyphs.json";

/// The character of every image: what `pack/glyphs.json` holds, and the
/// first free one for an image without one, written back when the file
/// changes. A file that is no JSON object goes to `glyphs.json.broken` and
/// the characters go by the names again; an entry that is no character of the
/// pack, or the character of a name before it, is left out and its image
/// takes a free one. Each of these is a warning.
pub fn glyphs(dir: &Path) -> (BTreeMap<String, char>, Vec<Problem>) {
    let warning = |key: &str, message: String| Problem {
        file: GLYPHS.into(),
        key: key.into(),
        message,
        line: None,
        warning: true,
    };
    let path = dir.join(GLYPHS);
    let (mut known, mut problems) = (BTreeMap::new(), Vec::new());
    let written = match fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => {
            // Read again by the next reload; nothing overwrites it meanwhile.
            problems.push(warning("", format!("cannot be read ({e}); the images take characters from the start")));
            return (pack::assign(&known, image_names(dir).iter().map(String::as_str)).0, problems);
        }
    };
    match written.as_deref().map(serde_json::from_str::<Value>) {
        None => {}
        Some(Ok(Value::Object(entries))) => {
            // The name that holds each character.
            let mut holders: BTreeMap<char, String> = BTreeMap::new();
            for (name, code) in entries {
                let message = match code.as_str().and_then(pack::from_code) {
                    Some(glyph) => match holders.get(&glyph) {
                        Some(holder) => format!("{code} is the character of {holder}; this image takes a free one"),
                        None => {
                            holders.insert(glyph, name.clone());
                            known.insert(name, glyph);
                            continue;
                        }
                    },
                    None => format!("{code} is no character of the pack; this image takes a free one"),
                };
                problems.push(warning(&name, message));
            }
        }
        Some(_) => {
            let kept = path.with_extension("json.broken");
            let moved = match fs::rename(&path, &kept) {
                Ok(()) => "kept as glyphs.json.broken".to_string(),
                Err(e) => format!("left where it is ({e})"),
            };
            problems.push(warning(
                "",
                format!("is no JSON object; it is {moved}, and the images take characters from the start"),
            ));
        }
    }
    let (glyphs, assigned) = pack::assign(&known, image_names(dir).iter().map(String::as_str));
    problems.extend(assigned.into_iter().map(|message| warning("", message)));
    let text = text_of(&glyphs);
    if written.as_ref() != Some(&text)
        && !(written.is_none() && glyphs.is_empty())
        && let Err(e) = write_glyphs(dir, &text)
    {
        problems.push(warning("", format!("cannot be written: {e}")));
    }
    (glyphs, problems)
}

/// `pack/glyphs.json` for `glyphs`, a name and the code of its character each.
fn text_of(glyphs: &BTreeMap<String, char>) -> String {
    let codes: Map<String, Value> =
        glyphs.iter().map(|(name, glyph)| (name.clone(), pack::code(*glyph).into())).collect();
    serde_json::to_string_pretty(&codes).unwrap_or_default() + "\n"
}

/// Writes `pack/glyphs.json`; a half written file never takes its place.
fn write_glyphs(dir: &Path, text: &str) -> io::Result<()> {
    let new = dir.join(format!("{GLYPHS}.new"));
    write(&new, text)?;
    fs::rename(new, dir.join(GLYPHS))
}

/// Writes `glyphs` in place of `pack/glyphs.json`, the file before kept in the folder `backup`.
pub fn import_glyphs(dir: &Path, backup: &str, glyphs: &BTreeMap<String, char>) -> io::Result<()> {
    match fs::copy(dir.join(GLYPHS), dir.join(backup).join("glyphs.json")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    write_glyphs(dir, &text_of(glyphs))
}

/// The PNG files of `images/` by name; a folder that is not there holds none.
fn pngs(dir: &Path) -> io::Result<BTreeMap<String, PathBuf>> {
    let entries = match fs::read_dir(dir.join(IMAGES)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e),
    };
    let mut out = BTreeMap::new();
    for entry in entries {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".png"));
        if let Some(name) = name.filter(|name| !name.is_empty() && path.is_file()) {
            out.insert(name.to_string(), path.clone());
        }
    }
    Ok(out)
}

/// The names of the images, for the texts; a folder that cannot be read holds none.
pub fn image_names(dir: &Path) -> Vec<String> {
    pngs(dir).map(|images| images.into_keys().collect()).unwrap_or_default()
}

/// The images with their bytes, for `/ui pack`.
pub fn images(dir: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    pngs(dir)?.into_iter().map(|(name, path)| Ok((name, fs::read(path)?))).collect()
}

/// Writes the pack and its files loose, in place of the ones before. The
/// archive is replaced whole, since a web server may serve it from there.
pub fn write_pack(dir: &Path, pack: &Pack) -> io::Result<()> {
    let loose = dir.join(PACK_FILES);
    match fs::remove_dir_all(&loose) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    for (path, bytes) in &pack.files {
        write(&loose.join(path), bytes)?;
    }
    let new = dir.join(format!("{PACK}.new"));
    write(&new, &pack.archive)?;
    fs::rename(new, dir.join(PACK))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// A data folder of its own for a test, with the images `names`.
    fn folder(name: &str, names: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tabasco-glyphs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(IMAGES)).expect("a folder");
        names.iter().for_each(|name| add(&dir, name));
        dir
    }

    fn add(dir: &Path, name: &str) {
        fs::write(dir.join(IMAGES).join(format!("{name}.png")), "the names count").expect("written");
    }

    /// `pack/glyphs.json`, read as JSON.
    fn file(dir: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(dir.join(GLYPHS)).unwrap_or_default()).unwrap_or_default()
    }

    /// Characters as their codes.
    fn codes(glyphs: &BTreeMap<String, char>) -> Value {
        glyphs.iter().map(|(name, glyph)| (name.clone(), json!(tabasco_core::pack::code(*glyph)))).collect()
    }

    /// `pack/glyphs.json` holding `text`.
    fn holding(dir: &Path, text: &str) {
        fs::create_dir_all(dir.join("pack")).expect("a folder");
        fs::write(dir.join(GLYPHS), text).expect("written");
    }

    #[test]
    fn glyphs_file_keeps_the_characters() {
        let dir = folder("keeps", &["coin", "logo"]);
        let (found, problems) = glyphs(&dir);
        assert_eq!((codes(&found), problems), (json!({ "coin": "E000", "logo": "E001" }), Vec::new()));
        assert_eq!(file(&dir), json!({ "coin": "E000", "logo": "E001" }));
        // A new image takes the next character; the others keep theirs.
        add(&dir, "apple");
        assert_eq!(codes(&glyphs(&dir).0), json!({ "apple": "E002", "coin": "E000", "logo": "E001" }));
        assert_eq!(file(&dir), json!({ "apple": "E002", "coin": "E000", "logo": "E001" }));
        // An image that is gone keeps its character.
        fs::remove_file(dir.join("images/coin.png")).expect("removed");
        add(&dir, "pear");
        assert_eq!(
            file(&{
                glyphs(&dir);
                dir.clone()
            })["pear"],
            json!("E003")
        );
        // Without the file the characters go by the names again.
        fs::remove_file(dir.join(GLYPHS)).expect("removed");
        add(&dir, "coin");
        assert_eq!(codes(&glyphs(&dir).0), json!({ "apple": "E000", "coin": "E001", "logo": "E002", "pear": "E003" }));
        // No image and no file: nothing is written.
        let empty = folder("empty", &[]);
        assert_eq!(glyphs(&empty), (BTreeMap::new(), Vec::new()));
        assert!(!empty.join("pack").exists());
    }

    #[test]
    fn broken_glyphs_file_is_put_aside() {
        let dir = folder("broken", &["coin", "logo"]);
        holding(&dir, "{ not json");
        let (found, problems) = glyphs(&dir);
        assert_eq!(codes(&found), json!({ "coin": "E000", "logo": "E001" }));
        assert_eq!(fs::read_to_string(dir.join("pack/glyphs.json.broken")).ok().as_deref(), Some("{ not json"));
        assert_eq!(file(&dir), json!({ "coin": "E000", "logo": "E001" }));
        let [problem] = problems.as_slice() else { panic!("one problem: {problems:?}") };
        assert!(problem.warning && problem.message.contains("glyphs.json.broken"), "{problem}");
    }

    #[test]
    fn glyphs_file_with_a_bad_entry() {
        let dir = folder("bad", &["apple", "bad", "coin", "logo", "pear"]);
        holding(&dir, r#"{ "apple": "1234", "bad": "zz", "coin": "E001", "logo": "E001", "pear": 7 }"#);
        let (found, problems) = glyphs(&dir);
        // Each bad entry is named, and its image takes a free character.
        let named: Vec<&str> = problems.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(named, ["apple", "bad", "logo", "pear"], "{problems:?}");
        let wanted = json!({ "apple": "E000", "bad": "E002", "coin": "E001", "logo": "E003", "pear": "E004" });
        assert_eq!((codes(&found), file(&dir)), (wanted.clone(), wanted));
    }
}
