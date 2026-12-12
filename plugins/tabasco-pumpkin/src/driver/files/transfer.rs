//! The documents of `/ui export` and `/ui import`, and the backup an import leaves.

use std::fs;
use std::io;
use std::path::Path;

use serde_json::Value;

use super::write;

/// The documents of `/ui export`, and the ones `/ui import` reads.
const EXPORT: &str = "export";
const IMPORT: &str = "import";
/// The files an import replaced, a folder per import.
const BACKUP: &str = "backup";

/// `2026-11-12-093000`: a time in milliseconds since 1970, in UTC.
pub fn stamp(now_ms: u64) -> String {
    let secs = now_ms / 1000;
    let (rest, days) = (secs % 86_400, i64::try_from(secs / 86_400).unwrap_or(0));
    // Days since 1970-01-01 to a date of the Gregorian calendar.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// `name` and `ext` in `folder`, with `-2`, `-3`, … when that is taken.
fn free(folder: &Path, name: &str, ext: &str) -> String {
    let taken = |candidate: &String| folder.join(candidate).exists();
    let numbered = (2..10_000).map(|n| format!("{name}-{n}{ext}"));
    std::iter::once(format!("{name}{ext}"))
        .chain(numbered)
        .find(|c| !taken(c))
        .unwrap_or_else(|| format!("{name}{ext}"))
}

/// Writes a document of `/ui export` as `export/tabasco-<time>.json`
/// and gives that path; a half written file never takes the name.
pub fn write_export(dir: &Path, document: &Value, now_ms: u64) -> io::Result<String> {
    let folder = dir.join(EXPORT);
    fs::create_dir_all(&folder)?;
    let name = free(&folder, &format!("tabasco-{}", stamp(now_ms)), ".json");
    let text = serde_json::to_string_pretty(document).map_err(io::Error::other)?;
    let new = folder.join(format!("{name}.new"));
    write(&new, text + "\n")?;
    fs::rename(new, folder.join(&name))?;
    Ok(format!("{EXPORT}/{name}"))
}

/// The text of the document `import/<name>`, or of `import/<name>.json`.
pub fn read_import(dir: &Path, name: &str) -> io::Result<String> {
    let folder = dir.join(IMPORT);
    match fs::read_to_string(folder.join(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && !name.ends_with(".json") => {
            fs::read_to_string(folder.join(format!("{name}.json")))
        }
        read => read,
    }
}

/// Copies the files `texts` replace to `backup/<time>/`, then writes `texts`
/// in their place and gives the backup folder. The new texts are written
/// next to the files first, so a full disk leaves the files as they were.
pub fn replace(dir: &Path, texts: &[(String, String)], now_ms: u64) -> io::Result<String> {
    let backups = dir.join(BACKUP);
    fs::create_dir_all(&backups)?;
    let name = free(&backups, &stamp(now_ms), "");
    fs::create_dir(backups.join(&name))?;
    for (file, _) in texts {
        match fs::copy(dir.join(file), backups.join(&name).join(file)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let new = |file: &str| dir.join(format!("{file}.new"));
    if let Err(e) = texts.iter().try_for_each(|(file, text)| write(&new(file), text)) {
        for (file, _) in texts {
            let _ = fs::remove_file(new(file));
        }
        return Err(e);
    }
    for (file, _) in texts {
        fs::rename(new(file), dir.join(file))?;
    }
    Ok(format!("{BACKUP}/{name}/"))
}
