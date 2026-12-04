//! The files of the plugin in its data folder: templates with comments written
//! on the first start, with an example in `images/` and in `pack/`, a copy of
//! the last set that worked, the candidate made
//! of the files and the images, the pack of `/ui pack`, and the documents of
//! `/ui export` and `/ui import` with the backup an import leaves. A file is
//! compared with the copy in `.generated/` byte for byte: one nobody changed
//! follows a new template, a changed one is kept and the keys it lacks are
//! named, except in a file of messages (`lang/en.toml`): the messages it
//! lacks are added at its end.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::Kind;
use pumbo_tabasco_core::api::config::{Candidate, Problem, Summary};
use pumbo_tabasco_core::config::commit::MESSAGES;
use pumbo_tabasco_core::config::format;
use pumbo_tabasco_core::engine::Core;
use pumbo_tabasco_core::pack::Pack;
use serde_json::Value;

use super::host::Level;

/// The files the plugin ships, with their templates.
pub const SHIPPED: &[(&str, &str)] = &[
    ("config.toml", include_str!("../../assets/config.toml")),
    ("tablist.toml", include_str!("../../assets/tablist.toml")),
    ("nametags.toml", include_str!("../../assets/nametags.toml")),
    ("scoreboard.toml", include_str!("../../assets/scoreboard.toml")),
    ("actionbar.toml", include_str!("../../assets/actionbar.toml")),
    ("chat.toml", include_str!("../../assets/chat.toml")),
    ("animations.toml", include_str!("../../assets/animations.toml")),
    ("conditions.toml", include_str!("../../assets/conditions.toml")),
];

/// Files by name, with their bytes.
type Files = &'static [(&'static str, &'static [u8])];

/// The examples of a new data folder, by folder: what goes into `images/`,
/// and what `/ui pack` writes to `pack/`.
const EXAMPLES: &[(&str, Files)] = &[
    (
        IMAGES,
        &[
            ("README.txt", include_bytes!("../../assets/images/README.txt")),
            ("heart.png", include_bytes!("../../assets/images/heart.png")),
        ],
    ),
    ("pack", &[("README.txt", include_bytes!("../../assets/pack/README.txt"))]),
];

/// Files of earlier builds and the files that took their place.
const RENAMED: &[(&str, &str)] = &[("sidebar.toml", "scoreboard.toml")];

/// Copies of what the plugin wrote.
const GENERATED: &str = ".generated";
/// What players hid (`/ui toggle`): the names of the parts by UUID.
pub const PLAYERS: &str = "data/players.json";
/// The whole set that worked last.
const LAST_GOOD: &str = "config.last-good";
/// The images of the owner: `images/coin.png` is `<img:coin>`.
const IMAGES: &str = "images";
/// The pack of `/ui pack`, and the same files loose for a pack of the server's own.
pub const PACK: &str = "pack/pumbotabasco.zip";
const PACK_FILES: &str = "pack/files";
/// The documents of `/ui export`, and the ones `/ui import` reads.
const EXPORT: &str = "export";
const IMPORT: &str = "import";
/// The files an import replaced, a folder per import.
const BACKUP: &str = "backup";

/// Lines for the server log.
pub type Log = Vec<(Level, String)>;

fn write(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}

/// Dotted keys of the values of a tree, without the tables around them.
fn keys(tree: &Value, at: &str, out: &mut BTreeSet<String>) {
    match tree {
        Value::Object(map) => {
            for (key, value) in map {
                keys(value, &if at.is_empty() { key.clone() } else { format!("{at}.{key}") }, out);
            }
        }
        _ => {
            out.insert(at.to_string());
        }
    }
}

/// Keys the template has and the file has not.
fn missing(template: &str, text: &str) -> Vec<String> {
    let (Ok(template), Ok(text)) = (format::parse(template), format::parse(text)) else { return Vec::new() };
    let (mut wanted, mut there) = (BTreeSet::new(), BTreeSet::new());
    keys(&template, "", &mut wanted);
    keys(&text, "", &mut there);
    wanted.difference(&there).cloned().collect()
}

/// Writes the template of every missing file; a file equal to its copy in
/// `.generated/` follows a new template.
pub fn prepare(dir: &Path, shipped: &[(&str, &str)]) -> Log {
    let mut log = Vec::new();
    for (name, template) in shipped {
        let (path, copy) = (dir.join(name), dir.join(GENERATED).join(name));
        let now = match text_of(&path, name) {
            Ok(now) => now,
            // The file of the owner stays as it is; the start names it.
            Err(_) => continue,
        };
        let follow = match now.as_deref() {
            None => Some(format!("PumboTabasco wrote {name}")),
            Some(text) if text == *template => None,
            Some(text) if fs::read_to_string(&copy).ok().as_deref() == Some(text) => {
                Some(format!("PumboTabasco: {name} follows the new template, nobody changed it"))
            }
            Some(text) => {
                let lacks = missing(template, text);
                if !lacks.is_empty() {
                    let mut named = lacks.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
                    if lacks.len() > 8 {
                        named.push_str(&format!(" and {} more", lacks.len() - 8));
                    }
                    let line = if name.starts_with(MESSAGES) && flat(text) {
                        match add_missing(&path, template, text, &lacks) {
                            Ok(()) => (Level::Info, format!("PumboTabasco added the new messages {named} to {name}")),
                            Err(e) => (Level::Warn, format!("PumboTabasco cannot write {name}: {e}")),
                        }
                    } else {
                        (Level::Warn, format!("PumboTabasco: {name} lacks {named}; their defaults apply"))
                    };
                    log.push(line);
                }
                None
            }
        };
        if let Some(line) = follow {
            match write(&path, template) {
                Ok(()) => log.push((Level::Info, line)),
                Err(e) => log.push((Level::Warn, format!("PumboTabasco cannot write {name}: {e}"))),
            }
        }
        if let Err(e) = write(&copy, template) {
            log.push((Level::Warn, format!("PumboTabasco cannot write {GENERATED}/{name}: {e}")));
        }
    }
    log
}

/// A file of keys and texts alone: a key added at its end stays outside every table.
fn flat(text: &str) -> bool {
    format::parse(text).is_ok_and(|tree| tree.as_object().is_some_and(|keys| !keys.values().any(Value::is_object)))
}

/// Adds the messages `lacks` at the end of a file of the owner, with the
/// texts of the template; what he wrote stays as it is.
fn add_missing(path: &Path, template: &str, text: &str, lacks: &[String]) -> io::Result<()> {
    let template = format::parse(template).unwrap_or_default();
    let mut out = text.trim_end().to_string();
    out.push_str(&format!("\n\n# Added by PumboTabasco {}\n", env!("CARGO_PKG_VERSION")));
    for key in lacks {
        if let Some(message) = template.get(key).and_then(Value::as_str) {
            out.push_str(&format!("{key} = {}\n", format::quoted(message)));
        }
    }
    write(path, out)
}

/// Writes the file of the messages of every built-in language on the first
/// start, and adds new messages to a file of the owner (`prepare`).
pub fn prepare_messages(dir: &Path) -> Log {
    let templates = super::lang_templates();
    let templates: Vec<(&str, &str)> = templates.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    prepare(dir, &templates)
}

/// Writes the examples of each folder the data folder lacks, once: their
/// copies in `.generated/` keep a folder the owner deleted from coming back,
/// and a folder he has keeps what he put there (an image more would move the
/// characters of his images).
fn examples(dir: &Path) -> Log {
    let mut log = Vec::new();
    for (folder, files) in EXAMPLES {
        if dir.join(folder).exists() || dir.join(GENERATED).join(folder).exists() {
            continue;
        }
        for (name, bytes) in *files {
            let name = format!("{folder}/{name}");
            match write(&dir.join(&name), bytes).and_then(|()| write(&dir.join(GENERATED).join(&name), bytes)) {
                Ok(()) => log.push((Level::Info, format!("PumboTabasco wrote {name}"))),
                Err(e) => log.push((Level::Warn, format!("PumboTabasco cannot write {name}: {e}"))),
            }
        }
    }
    log
}

/// The text of a file, `None` when it is not there; any other error of
/// reading (a file that is no UTF-8) is a problem of that file.
fn text_of(path: &Path, name: &str) -> Result<Option<String>, Problem> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Problem {
            file: name.to_string(),
            key: String::new(),
            message: format!("cannot be read ({e}); save it as UTF-8"),
            line: None,
            warning: false,
        }),
    }
}

/// A warning for each file of an earlier build that is still in the folder:
/// it is not read, and the file that took its place is named.
fn renamed(dir: &Path) -> Vec<Problem> {
    let there = RENAMED.iter().filter(|(old, _)| dir.join(old).is_file());
    there
        .map(|(old, new)| Problem {
            file: (*old).to_string(),
            key: String::new(),
            message: format!("is not read any more; its settings belong in {new}, so move what you changed there"),
            line: None,
            warning: true,
        })
        .collect()
}

/// The shipped files and the files of messages.
fn names(shipped: &[(&str, &str)]) -> Vec<String> {
    shipped.iter().map(|(name, _)| name.to_string()).chain(super::lang_files().map(|(_, file)| file)).collect()
}

/// The texts of the shipped files and of the messages, and the files that
/// cannot be read; a missing one gets its defaults.
pub fn candidate(dir: &Path, shipped: &[(&str, &str)]) -> (Candidate, Vec<Problem>) {
    let (mut texts, mut problems) = (Vec::new(), Vec::new());
    for name in names(shipped) {
        match text_of(&dir.join(&name), &name) {
            Ok(Some(text)) => texts.push((name, text)),
            Ok(None) => {}
            Err(problem) => problems.push(problem),
        }
    }
    (Candidate::from_texts(texts).with_images(image_names(dir)), problems)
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

/// Writes a document of `/ui export` as `export/pumbotabasco-<time>.json`
/// and gives that path; a half written file never takes the name.
pub fn write_export(dir: &Path, document: &Value, now_ms: u64) -> io::Result<String> {
    let folder = dir.join(EXPORT);
    fs::create_dir_all(&folder)?;
    let name = free(&folder, &format!("pumbotabasco-{}", stamp(now_ms)), ".json");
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

/// Keeps the whole set that just worked; a half written copy never replaces
/// the last one.
fn keep(dir: &Path, set: &Candidate, shipped: &[(&str, &str)]) -> io::Result<()> {
    let new = dir.join(format!("{LAST_GOOD}.new"));
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new)?;
    for name in names(shipped) {
        if let Some(text) = set.text(&name) {
            write(&new.join(&name), text)?;
        }
    }
    let old = dir.join(LAST_GOOD);
    let _ = fs::remove_dir_all(&old);
    fs::rename(&new, &old)
}

/// The last set that worked, with the images there are now.
fn last_good(dir: &Path, shipped: &[(&str, &str)]) -> Option<Candidate> {
    dir.join(LAST_GOOD).is_dir().then(|| candidate(&dir.join(LAST_GOOD), shipped).0.with_images(image_names(dir)))
}

fn applied(dir: &Path, set: &Candidate, shipped: &[(&str, &str)], summary: &Summary, log: &mut Log) {
    log.extend(summary.warnings.iter().map(|w| (Level::Warn, format!("PumboTabasco: {w}"))));
    // A message the plugin no longer has, or a key with a typo.
    for (code, file) in super::lang_files() {
        let unused = set.text(&file).map(|text| super::lang_with(code, Some(text)).1).unwrap_or_default();
        log.extend(unused.into_iter().map(|w| (Level::Warn, format!("PumboTabasco: {file}: {w}"))));
    }
    if let Err(e) = keep(dir, set, shipped) {
        log.push((Level::Warn, format!("PumboTabasco cannot keep {LAST_GOOD}/: {e}")));
    }
}

/// The start: the files as they are; a set with an error gives way to the
/// last set that worked, and without one the features whose files have an
/// error are off while the rest starts.
pub fn start(dir: &Path, shipped: &[(&str, &str)], core: &mut Core) -> Log {
    let mut log = prepare(dir, shipped);
    log.extend(examples(dir));
    log.extend(renamed(dir).iter().map(|p| (Level::Warn, format!("PumboTabasco: {p}"))));
    let (files, unreadable) = candidate(dir, shipped);
    let problems = if unreadable.is_empty() {
        match core.commit(files.clone()) {
            Ok(summary) => {
                applied(dir, &files, shipped, &summary, &mut log);
                return log;
            }
            Err(problems) => problems,
        }
    } else {
        unreadable
    };
    log.extend(problems.iter().map(|p| (Level::Warn, format!("PumboTabasco: {p}"))));
    if let Some(good) = last_good(dir, shipped)
        && core.commit(good).is_ok()
    {
        let line = format!(
            "PumboTabasco started with the last files that worked, from {LAST_GOOD}/; fix the files and use /ui reload"
        );
        log.push((Level::Warn, line));
        return log;
    }
    // A file the others use (`animations.toml`) takes along the files whose
    // texts show what it held.
    let (mut broken, mut problems) = (BTreeSet::new(), problems);
    loop {
        let found: Vec<String> =
            problems.iter().filter(|p| !p.warning && !broken.contains(&p.file)).map(|p| p.file.clone()).collect();
        if found.is_empty() {
            log.extend(problems.iter().map(|p| (Level::Warn, format!("PumboTabasco runs without its files: {p}"))));
            return log;
        }
        broken.extend(found);
        match core.commit(broken.iter().fold(files.clone(), |set, file| set.off(file))) {
            Ok(_) => break,
            Err(more) => {
                log.extend(more.iter().filter(|p| !p.warning).map(|p| (Level::Warn, format!("PumboTabasco: {p}"))));
                problems = more;
            }
        }
    }
    for file in broken {
        log.push((Level::Warn, format!("PumboTabasco: {file} has an error, its feature is off until /ui reload")));
    }
    log
}

/// The kept choices to hide (`/ui toggle`), by the names of `names`. A file
/// that is no JSON object is moved to `players.json.broken` and named in the
/// log, so the next choice does not lose it in silence.
pub fn load_hidden(dir: &Path, names: &[(&str, Kind)]) -> (Vec<(Uuid, Kind)>, Log) {
    let path = dir.join(PLAYERS);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Vec::new(), Vec::new()),
        Err(e) => return (Vec::new(), vec![(Level::Warn, format!("PumboTabasco cannot read {PLAYERS}: {e}"))]),
    };
    let Ok(Value::Object(players)) = serde_json::from_str::<Value>(&text) else {
        let kept = path.with_extension("json.broken");
        let moved = match fs::rename(&path, &kept) {
            Ok(()) => "kept as players.json.broken".to_string(),
            Err(e) => format!("left where it is ({e})"),
        };
        let line =
            format!("PumboTabasco: {PLAYERS} is no JSON object, so no choice of a player applies; it is {moved}");
        return (Vec::new(), vec![(Level::Warn, line)]);
    };
    let mut out = Vec::new();
    for (uuid, hidden) in &players {
        let Some(uuid) = Uuid::parse(uuid) else { continue };
        for name in hidden.as_array().into_iter().flatten().filter_map(Value::as_str) {
            out.extend(names.iter().filter(|(n, _)| *n == name).map(|(_, kind)| (uuid, *kind)));
        }
    }
    (out, Vec::new())
}

/// Keeps the choices to hide; a half written file never replaces the last one.
pub fn save_hidden(dir: &Path, hidden: &[(Uuid, Kind)], names: &[(&str, Kind)]) -> io::Result<()> {
    let mut players: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (uuid, kind) in hidden {
        for (name, _) in names.iter().filter(|(_, k)| k == kind) {
            players.entry(uuid.to_string()).or_default().push(name);
        }
    }
    let text = serde_json::to_string_pretty(&players).map_err(io::Error::other)?;
    let (path, new) = (dir.join(PLAYERS), dir.join(format!("{PLAYERS}.new")));
    write(&new, &(text + "\n"))?;
    fs::rename(&new, &path)
}

/// `/ui reload`: the files as they are now; a set with an error changes nothing.
pub fn reload(dir: &Path, shipped: &[(&str, &str)], core: &mut Core) -> Result<(Summary, Log), Vec<Problem>> {
    let (files, unreadable) = candidate(dir, shipped);
    if !unreadable.is_empty() {
        return Err(unreadable.into_iter().chain(renamed(dir)).collect());
    }
    let mut summary =
        core.commit(files.clone()).map_err(|problems| problems.into_iter().chain(renamed(dir)).collect::<Vec<_>>())?;
    summary.warnings.extend(renamed(dir));
    let mut log = Vec::new();
    applied(dir, &files, shipped, &summary, &mut log);
    Ok((summary, log))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;
    use std::rc::Rc;

    use pumbo_tabasco_core::api::{Caps, Module, ModuleIn, ModuleOut};
    use pumbo_tabasco_core::config::read::read;
    use pumbo_tabasco_core::config::schema;
    use pumbo_tabasco_core::config::types::Settings;
    use pumbo_tabasco_core::engine::Core;
    use pumbo_tabasco_core::modules::actionbar::ActionbarConfig;
    use pumbo_tabasco_core::modules::chat::ChatConfig;
    use pumbo_tabasco_core::modules::nametags::NametagsConfig;
    use pumbo_tabasco_core::modules::scoreboard::ScoreboardConfig;
    use pumbo_tabasco_core::modules::tablist::{Tablist, TablistConfig};
    use serde_json::Value;

    use super::*;

    /// A module that keeps the section it got.
    #[derive(Debug)]
    struct Recorder {
        file: &'static str,
        got: Rc<RefCell<Option<Value>>>,
    }

    impl Module for Recorder {
        fn file(&self) -> Option<&'static str> {
            Some(self.file)
        }

        fn handle(&mut self, message: &ModuleIn, _: &mut Vec<ModuleOut>) {
            if let ModuleIn::Configure(section) = message
                && !section.is_null()
            {
                *self.got.borrow_mut() = Some(section.clone());
            }
        }
    }

    type Got = Rc<RefCell<Option<Value>>>;

    fn core() -> (Core, Got, Got) {
        let (lines, other): (Got, Got) = Default::default();
        let modules: Vec<Box<dyn Module>> = vec![
            Box::new(Recorder { file: "lines.toml", got: lines.clone() }),
            Box::new(Recorder { file: "other.toml", got: other.clone() }),
        ];
        (Core::new(Caps::pumpkin(), modules), lines, other)
    }

    const SHIPPED: &[(&str, &str)] =
        &[("config.toml", "language = \"en\"\n"), ("lines.toml", "a = 1\n"), ("other.toml", "b = 2\n")];

    /// A data folder of its own for a test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pumbotabasco-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn write(dir: &Path, file: &str, text: &str) {
        fs::write(dir.join(file), text).expect("written");
    }

    #[test]
    fn templates_match_the_schema() {
        let (name, text) = super::SHIPPED.iter().find(|(name, _)| *name == "config.toml").expect("shipped");
        let (settings, warnings) = read::<Settings>(name, text).expect("reads without an error");
        assert_eq!(warnings, Vec::new());
        assert_eq!(settings, Settings::default());
        let tree = pumbo_tabasco_core::config::format::parse(text).expect("a tree");
        for key in schema::keys(&schema::settings()) {
            let pointer = format!("/{}", key.path.replace('.', "/"));
            assert!(tree.pointer(&pointer).is_some(), "{} is not in the shipped file", key.path);
        }
        let (_, tablist) = super::SHIPPED.iter().find(|(name, _)| *name == "tablist.toml").expect("shipped");
        let tablist = read::<TablistConfig>("tablist.toml", tablist).expect("reads without an error");
        assert_eq!(tablist, (TablistConfig::default(), Vec::new()));
        let (_, nametags) = super::SHIPPED.iter().find(|(name, _)| *name == "nametags.toml").expect("shipped");
        let nametags = read::<NametagsConfig>("nametags.toml", nametags).expect("reads without an error");
        assert_eq!(nametags, (NametagsConfig::default(), Vec::new()));
        let (_, scoreboard) = super::SHIPPED.iter().find(|(name, _)| *name == "scoreboard.toml").expect("shipped");
        let scoreboard = read::<ScoreboardConfig>("scoreboard.toml", scoreboard).expect("reads without an error");
        assert_eq!(scoreboard, (ScoreboardConfig::default(), Vec::new()));
        let (_, actionbar) = super::SHIPPED.iter().find(|(name, _)| *name == "actionbar.toml").expect("shipped");
        let actionbar = read::<ActionbarConfig>("actionbar.toml", actionbar).expect("reads without an error");
        assert_eq!(actionbar, (ActionbarConfig::default(), Vec::new()));
        let (_, chat) = super::SHIPPED.iter().find(|(name, _)| *name == "chat.toml").expect("shipped");
        let chat = read::<ChatConfig>("chat.toml", chat).expect("reads without an error");
        assert_eq!(chat, (ChatConfig::default(), Vec::new()));
        // Together, with every reference between them.
        let mut core = Core::new(Caps::pumpkin(), pumbo_tabasco_core::modules::all());
        let files = super::SHIPPED.iter().map(|(name, text)| (name.to_string(), text.to_string()));
        let summary = core.commit(Candidate::from_texts(files)).expect("the shipped files commit");
        assert_eq!(summary.warnings, Vec::new());
        // Chat and the action bar are off in the shipped file; with them on, their files commit the same.
        let files = super::SHIPPED.iter().map(|(name, text)| {
            let text = if *name == "config.toml" {
                text.replace("chat = false", "chat = true ").replace("actionbar = false", "actionbar = true ")
            } else {
                text.to_string()
            };
            (name.to_string(), text)
        });
        let summary = core.commit(Candidate::from_texts(files)).expect("the shipped files commit with chat");
        assert_eq!(summary.warnings, Vec::new());
        assert!(core.section("chat.toml").is_some_and(|s| !s.is_null()));
        assert!(core.section("actionbar.toml").is_some_and(|s| !s.is_null()));
    }

    #[test]
    fn broken_file_at_start_uses_the_last_good_set() {
        let dir = folder("last-good");
        let (mut first, _, _) = core();
        start(&dir, SHIPPED, &mut first);
        write(&dir, "config.toml", "language = \"pl\"\n");
        write(&dir, "lines.toml", "a = 2\n");
        assert!(reload(&dir, SHIPPED, &mut first).is_ok());
        // Later one file changes well and another one breaks; then a restart.
        write(&dir, "config.toml", "language = \"en\"\n");
        write(&dir, "lines.toml", "a = [\n");
        let (mut again, lines, other) = core();
        let log = start(&dir, SHIPPED, &mut again);
        assert_eq!(again.settings().language, "pl", "{log:?}");
        assert_eq!(*lines.borrow(), Some(serde_json::json!({ "a": 2 })));
        assert!(other.borrow().is_some());
        assert!(log.iter().any(|(_, line)| line.contains("lines.toml, line 1")), "{log:?}");
        assert!(log.iter().any(|(_, line)| line.contains("config.last-good")), "{log:?}");
    }

    #[test]
    fn without_a_good_set_only_that_feature_is_off() {
        let dir = folder("no-good-set");
        fs::create_dir_all(&dir).expect("a folder");
        write(&dir, "config.toml", "language = \"pl\"\n");
        write(&dir, "lines.toml", "a = [\n");
        let (mut core, lines, other) = core();
        let log = start(&dir, SHIPPED, &mut core);
        assert_eq!(core.settings().language, "pl");
        assert_eq!(*lines.borrow(), None, "{log:?}");
        assert_eq!(*other.borrow(), Some(serde_json::json!({ "b": 2 })));
        assert!(log.iter().any(|(_, line)| line.contains("lines.toml") && line.contains("off")), "{log:?}");
    }

    #[test]
    fn broken_file_takes_the_files_that_use_it_along() {
        let dir = folder("used");
        fs::create_dir_all(&dir).expect("a folder");
        write(&dir, "config.toml", "language = \"pl\"\n");
        write(&dir, "tablist.toml", "header = [\"%animation:wave%\"]\n");
        write(&dir, "animations.toml", "[wave]\nframes = 5\n");
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let shipped = [("config.toml", ""), ("tablist.toml", ""), ("animations.toml", "")];
        let log = start(&dir, &shipped, &mut core);
        assert_eq!(core.settings().language, "pl", "{log:?}");
        let off = |file: &str| log.iter().any(|(_, line)| line.contains(&format!("{file} has an error")));
        assert!(off("animations.toml") && off("tablist.toml"), "{log:?}");
    }

    #[test]
    fn failed_reload_keeps_the_running_config() {
        let dir = folder("reload");
        let (mut core, _, _) = core();
        start(&dir, SHIPPED, &mut core);
        write(&dir, "config.toml", "language = \"pl\"\n");
        assert!(reload(&dir, SHIPPED, &mut core).is_ok());
        write(&dir, "config.toml", "language = 5\n");
        let problems = reload(&dir, SHIPPED, &mut core).expect_err("refused");
        assert_eq!((problems[0].file.as_str(), problems[0].key.as_str()), ("config.toml", "language"));
        assert_eq!(core.settings().language, "pl");
        let kept = fs::read_to_string(dir.join("config.last-good/config.toml")).expect("the last good set");
        assert_eq!(kept, "language = \"pl\"\n");
    }

    /// Outside the plan: the names of exports and backups, in UTC.
    #[test]
    fn stamp_is_the_date_and_time_in_utc() {
        assert_eq!(stamp(0), "1970-01-01-000000");
        assert_eq!(stamp(946_684_799_999), "1999-12-31-235959");
        assert_eq!(stamp(951_868_800_000), "2000-03-01-000000");
        assert_eq!(stamp(1_709_251_199_000), "2024-02-29-235959");
        assert_eq!(stamp(1_794_472_762_500), "2026-11-12-083922");
    }

    /// A new data folder has `images/` and `pack/` with an example each, and
    /// an example the owner deleted, a whole folder too, stays deleted.
    #[test]
    fn first_start_writes_the_examples_once() {
        let dir = folder("examples");
        let (mut core, _, _) = core();
        start(&dir, SHIPPED, &mut core);
        let heart = fs::read(dir.join("images/heart.png")).unwrap_or_default();
        let pack = pumbo_tabasco_core::pack::build(&[("heart".to_string(), heart)].into());
        assert_eq!(pack.map(|p| p.warnings), Ok(Vec::new()), "an image /ui pack takes as it is");
        assert_eq!(image_names(&dir), ["heart"]);
        for readme in ["images/README.txt", "pack/README.txt"] {
            let text = fs::read_to_string(dir.join(readme)).unwrap_or_default();
            assert!(text.contains("/ui pack") && text.contains("resource-pack.url"), "{readme}: {text}");
        }
        fs::remove_file(dir.join("images/heart.png")).expect("removed");
        fs::remove_dir_all(dir.join("pack")).expect("removed");
        start(&dir, SHIPPED, &mut core);
        assert!(!dir.join("images/heart.png").exists() && !dir.join("pack").exists());
        // An `images/` of the owner gets no example: it would move the characters of his images.
        let dir = folder("own-images");
        fs::create_dir_all(dir.join("images")).expect("a folder");
        write(&dir, "images/coin.png", "the names count, not the pixels");
        start(&dir, SHIPPED, &mut core);
        assert_eq!(image_names(&dir), ["coin"]);
    }

    #[test]
    fn untouched_file_follows_a_new_template() {
        let dir = folder("follows");
        prepare(&dir, &[("config.toml", "language = \"en\"\n")]);
        let log = prepare(&dir, &[("config.toml", "# new\nlanguage = \"en\"\n")]);
        assert_eq!(fs::read_to_string(dir.join("config.toml")).expect("a file"), "# new\nlanguage = \"en\"\n");
        assert!(log.iter().any(|(_, line)| line.contains("config.toml")), "{log:?}");
    }

    #[test]
    fn changed_file_is_kept_and_missing_keys_are_named() {
        let dir = folder("kept");
        prepare(&dir, &[("config.toml", "language = \"en\"\n")]);
        write(&dir, "config.toml", "language = \"pl\"\n");
        let template = "language = \"en\"\n\n[performance]\nmax-ms-per-tick = 2\n";
        let log = prepare(&dir, &[("config.toml", template)]);
        assert_eq!(fs::read_to_string(dir.join("config.toml")).expect("a file"), "language = \"pl\"\n");
        assert!(
            log.iter().any(|(level, line)| *level == Level::Warn && line.contains("performance.max-ms-per-tick")),
            "{log:?}"
        );
        let (settings, _) = read::<Settings>("config.toml", "language = \"pl\"\n").expect("a file");
        assert_eq!(settings.performance.max_ms_per_tick, 2);
    }

    #[test]
    fn unreadable_file_is_kept_and_named() {
        let dir = folder("unreadable");
        let (mut first, _, _) = core();
        start(&dir, SHIPPED, &mut first);
        // Saved in Windows-1250: "Zażółć" is no UTF-8 there.
        let mut owner = b"a = \"Za".to_vec();
        owner.extend([0xbf, 0xf3, 0xb3, 0xe6]);
        owner.extend(b"\"\n");
        fs::write(dir.join("lines.toml"), &owner).expect("written");
        let refused = reload(&dir, SHIPPED, &mut first).map(|_| ()).unwrap_err();
        assert_eq!(refused.iter().map(|p| p.file.as_str()).collect::<Vec<_>>(), ["lines.toml"]);
        assert!(refused.iter().all(|p| p.message.contains("UTF-8")), "{refused:?}");
        let (mut again, _, _) = core();
        let log = start(&dir, SHIPPED, &mut again);
        assert_eq!(fs::read(dir.join("lines.toml")).expect("there"), owner, "the file of the owner stays");
        assert!(log.iter().any(|(_, line)| line.contains("lines.toml") && line.contains("UTF-8")), "{log:?}");
        assert!(!log.iter().any(|(_, line)| line.contains("wrote lines.toml")), "{log:?}");
    }

    /// The scoreboard was called the sidebar before: a file and a switch of
    /// that name are not read, and the log says what took their place.
    #[test]
    fn old_sidebar_file_and_switch_are_named() {
        let dir = folder("renamed");
        fs::create_dir_all(&dir).expect("a folder");
        write(&dir, "sidebar.toml", "[[boards]]\ntitle = \"Old\"\nlines = [\"a\"]\n");
        write(&dir, "config.toml", "[features]\nsidebar = false\n");
        let named = |log: &Log, old: &str, new: &str| {
            log.iter().filter(|(level, line)| *level == Level::Warn && line.contains(old) && line.contains(new)).count()
        };
        let mut core = Core::new(Caps::pumpkin(), pumbo_tabasco_core::modules::all());
        let log = start(&dir, super::SHIPPED, &mut core);
        assert_eq!(named(&log, "sidebar.toml", "scoreboard.toml"), 1, "{log:?}");
        assert_eq!(named(&log, "features.sidebar", "features.scoreboard"), 1, "{log:?}");
        let (summary, log) = reload(&dir, super::SHIPPED, &mut core).expect("a good set");
        assert_eq!(named(&log, "sidebar.toml", "scoreboard.toml"), 1, "{log:?}");
        assert_eq!(named(&log, "features.sidebar", "features.scoreboard"), 1, "{log:?}");
        assert_eq!(summary.warnings.len(), 2, "both count in the reply of /ui reload: {:?}", summary.warnings);
        // Without the old file nothing is said about it.
        fs::remove_file(dir.join("sidebar.toml")).expect("removed");
        let (_, log) = reload(&dir, super::SHIPPED, &mut core).expect("a good set");
        assert_eq!(named(&log, "sidebar.toml", "scoreboard.toml"), 0, "{log:?}");
    }
}
