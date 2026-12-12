//! The images of `images/` and the pack `/ui pack` writes from them.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tabasco_core::pack::Pack;

use super::{IMAGES, write};

/// The pack of `/ui pack`, and the same files loose for a pack of the server's own.
pub const PACK: &str = "pack/tabasco.zip";
const PACK_FILES: &str = "pack/files";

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
