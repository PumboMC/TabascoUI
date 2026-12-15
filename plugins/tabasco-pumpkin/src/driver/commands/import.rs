//! `/ui import <file>`: a document of `/ui export` from `import/`. It is
//! checked whole first; then the files it
//! replaces go to `backup/<time>/`, the new ones are written with the comments
//! of their schema, and they are read like `/ui reload` reads them.

use std::io;
use std::path::Path;

use pumbo_common::clock;
use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use tabasco_core::api::config::{Candidate, Problem};
use tabasco_core::config::export;

use super::{Run, reload};
use crate::driver::files::{self, SHIPPED};
use crate::driver::host::{Host, Level};
use crate::driver::state::{Shared, with};

pub fn sub() -> Sub<Run> {
    Sub::new("import", "import", Run::Import)
        .usage("<file>", 1)
        .description("import-description")
        .details("import-details")
}

/// `name` is a file in `import/`, with or without `.json`.
pub fn reply(lang: &Lang, state: &Shared, host: &mut impl Host, dir: &Path, name: &str) -> Text {
    let arg = |text: &str| Args::new().arg(style::value(text));
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
        return style::error(lang, "import-name", &arg(name));
    }
    let shown = format!("import/{name}");
    let text = match files::read_import(dir, name) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return style::error(lang, "import-missing", &arg(&shown)),
        Err(e) => return style::error(lang, "import-failed", &arg(&format!("{shown}: {e}"))),
    };
    // The whole document is checked before any file changes.
    let images = files::image_names(dir);
    let checked = with(state, host, |s| -> Result<Vec<(String, String)>, Vec<Problem>> {
        let texts = export::read(&shown, &text, SHIPPED, &s.core.schemas())?;
        s.core.check(&Candidate::from_texts(texts.clone()).with_images(images))?;
        Ok(texts)
    });
    let texts = match checked {
        None => return style::error(lang, "command-error", &Args::new()),
        Some(Err(problems)) => return reload::refused(lang, host, "import-failed", &problems),
        Some(Ok(texts)) => texts,
    };
    let backup = match files::replace(dir, &texts, clock::now_ms()) {
        Ok(backup) => backup,
        Err(e) => return style::error(lang, "import-unwritable", &arg(&e.to_string())),
    };
    // The characters of the images of the other server, so the same pack fits both.
    if let Some(glyphs) = export::glyphs(&text)
        && let Err(e) = files::import_glyphs(dir, &backup, &glyphs)
    {
        host.log(Level::Warn, &format!("TabascoUI cannot write {}: {e}", files::GLYPHS));
    }
    let mut reply = style::success(lang, "import-done", &arg(&shown).arg(style::value(backup)));
    reply.extend(reload::reply(lang, state, host, dir));
    reply
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};
    use tabasco_core::config::format;

    use crate::driver::commands::{self, Sender};
    use crate::driver::files::SHIPPED;
    use crate::driver::host::Level;
    use crate::driver::lifecycle;
    use crate::testing::block_on;
    use crate::testing::scenario::Stack;

    /// A data folder of its own for a test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tabasco-import-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a folder");
        dir
    }

    /// The plugin as it starts with the files of `dir`.
    fn started(dir: &Path) -> Stack {
        let mut stack = Stack::new();
        lifecycle::start(&stack.state, &mut stack.host, dir);
        stack
    }

    /// A command from the console: the reply, line by line.
    fn run(stack: &mut Stack, dir: &Path, line: &str) -> Vec<String> {
        let lang = crate::driver::lang("en");
        let allowed = |_: &str| true;
        let sender = Sender { lang: &lang, console: true, allowed: &allowed, dir, player: None };
        let words: Vec<String> = line.split_whitespace().map(String::from).collect();
        let reply = block_on(commands::run(&words, &sender, &stack.state, &mut stack.host));
        reply.plain().lines().map(String::from).collect()
    }

    /// `/ui export`: the document it wrote.
    fn export(stack: &mut Stack, dir: &Path) -> Value {
        let reply = run(stack, dir, "export");
        let path = reply.iter().find_map(|l| l.split_whitespace().find(|w| w.starts_with("export/"))).expect("a path");
        let text = fs::read_to_string(dir.join(path.trim_end_matches(['.', ',', ':']))).expect("the document");
        serde_json::from_str(&text).expect("JSON")
    }

    /// `document` as `import/<name>`.
    fn put(dir: &Path, name: &str, document: &Value) {
        fs::create_dir_all(dir.join("import")).expect("a folder");
        fs::write(dir.join("import").join(name), document.to_string()).expect("written");
    }

    /// Every file under `dir` but `import/`, by its path from there.
    fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(dir).expect("a folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    walk(root, &path, out);
                } else {
                    out.insert(
                        path.strip_prefix(root).expect("inside").to_path_buf(),
                        fs::read(&path).expect("a file"),
                    );
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out.retain(|path, _| !path.starts_with("import"));
        out
    }

    fn header(stack: &Stack) -> Value {
        let state = stack.state.borrow();
        state.core.section("tablist.toml").map(|s| s["header"].clone()).unwrap_or_default()
    }

    #[test]
    fn import_keeps_a_backup_of_the_old_files() {
        let dir = folder("backup");
        let mut stack = started(&dir);
        fs::write(dir.join("tablist.toml"), "header = [\"Old\"]\n").expect("written");
        run(&mut stack, &dir, "reload");
        let mut document = export(&mut stack, &dir);
        document["files"]["tablist.toml"]["header"] = json!(["New", "<gold>second"]);
        put(&dir, "new.json", &document);
        let before = snapshot(&dir);
        let reply = run(&mut stack, &dir, "import new.json");
        // The old files, all of them, as they were.
        let backups: Vec<PathBuf> =
            fs::read_dir(dir.join("backup")).expect("backup/").map(|e| e.expect("an entry").path()).collect();
        assert_eq!(backups.len(), 1, "{reply:#?}");
        let backup = &backups[0];
        for (name, _) in SHIPPED {
            assert_eq!(fs::read(backup.join(name)).ok(), before.get(Path::new(name)).cloned(), "{name}");
        }
        let shown = backup.strip_prefix(&dir).expect("inside").to_string_lossy().into_owned();
        assert!(reply.iter().any(|l| l.contains("import/new.json") && l.contains(&shown)), "{shown}: {reply:#?}");
        // The new file, with the comment of each key, and the running configuration.
        let written = fs::read_to_string(dir.join("tablist.toml")).expect("written");
        assert_eq!(format::parse(&written).map(|t| t["header"].clone()), Ok(json!(["New", "<gold>second"])));
        assert!(written.contains("# Lines above the player list, one text per line.\nheader = [\n"), "{written}");
        assert_eq!(header(&stack), json!(["New", "<gold>second"]));
        let alfa = stack.host.join("Alfa");
        stack.calm();
        assert_eq!(stack.host.client(alfa).header.plain_text(), "New\nsecond");
        // The next import has a backup of its own, though it comes in the same second.
        run(&mut stack, &dir, "import new.json");
        assert_eq!(fs::read_dir(dir.join("backup")).expect("backup/").count(), 2);
    }

    #[test]
    fn export_and_import_carry_the_characters_of_the_images() {
        let from = folder("glyphs-from");
        fs::create_dir_all(from.join("images")).expect("a folder");
        for name in ["coin", "logo"] {
            fs::write(from.join("images").join(format!("{name}.png")), "the names count").expect("written");
        }
        fs::create_dir_all(from.join("pack")).expect("a folder");
        fs::write(from.join("pack/glyphs.json"), r#"{ "coin": "E005", "logo": "E002" }"#).expect("written");
        let mut stack = started(&from);
        let document = export(&mut stack, &from);
        assert_eq!(document["glyphs"], json!({ "coin": "E005", "logo": "E002" }));
        // Another server takes the characters, and its backup keeps its own file.
        let to = folder("glyphs-to");
        let mut other = started(&to);
        let own = fs::read_to_string(to.join("pack/glyphs.json")).expect("the file of the first start");
        put(&to, "from.json", &document);
        run(&mut other, &to, "import from.json");
        let text = fs::read_to_string(to.join("pack/glyphs.json")).expect("written");
        let written: Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!((&written["coin"], &written["logo"]), (&json!("E005"), &json!("E002")), "{text}");
        let backup = fs::read_dir(to.join("backup")).expect("backup/").next().expect("one").expect("an entry").path();
        assert_eq!(fs::read_to_string(backup.join("glyphs.json")).ok(), Some(own));
    }

    #[test]
    fn bad_document_changes_no_file() {
        let dir = folder("bad");
        let mut stack = started(&dir);
        let mut document = export(&mut stack, &dir);
        let good = document.clone();
        // A text that does not compile: the check refuses the whole document.
        document["files"]["tablist.toml"]["header"] = json!(["%x_y@lobby%"]);
        document["files"]["config.toml"]["language"] = json!("pl");
        put(&dir, "bad.json", &document);
        let mut other = good.clone();
        other["format"] = json!(2);
        put(&dir, "other.json", &other);
        let before = snapshot(&dir);
        let running = header(&stack);
        for (line, wanted) in [
            ("import bad.json", "tablist.toml: header[0]"),
            ("import other.json", "format"),
            ("import nope.json", "import/nope.json"),
            ("import ../config.toml", "../config.toml"),
        ] {
            let reply = run(&mut stack, &dir, line);
            assert!(reply.iter().any(|l| l.contains(wanted)), "{line}: {reply:#?}");
            assert_eq!(snapshot(&dir), before, "{line} changed a file");
            assert_eq!(header(&stack), running, "{line}");
            assert_eq!(stack.state.borrow().core.settings().language, "en", "{line}");
        }
        assert!(!dir.join("backup").exists());
        // Every problem of the document goes to the log.
        let logged =
            |what: &str| stack.host.log.iter().any(|(level, line)| *level == Level::Warn && line.contains(what));
        assert!(logged("tablist.toml: header[0]"), "{:?}", stack.host.log);
    }

    #[test]
    fn imported_files_load_without_warnings() {
        let dir = folder("load");
        let mut stack = started(&dir);
        // The shipped files with changes, all of them good: another language,
        // a text with a backslash, a design and an animation more.
        let changed = |name: &str, from: &str, to: &str| {
            let text = fs::read_to_string(dir.join(name)).expect("written by the start");
            assert!(text.contains(from), "{name}");
            fs::write(dir.join(name), text.replace(from, to)).expect("written");
        };
        changed("config.toml", "language = \"en\"", "language = \"pl\"");
        changed("tablist.toml", "\"&6&lMy server\",", "'a \\<b>',");
        changed("tablist.toml", "# [[designs]]", "[[designs]]\nwhen = \"slow\"\nheader = [\"x\"]\n\n# [[designs]]");
        changed("animations.toml", "[welcome]", "[wave]\nframes = [\"a\", \"b\"]\n\n[welcome]");
        let reply = run(&mut stack, &dir, "reload");
        assert_eq!(reply.len(), 1, "{reply:#?}");
        let document = export(&mut stack, &dir);
        put(&dir, "all.json", &document);
        for (name, template) in SHIPPED {
            fs::write(dir.join(name), template).expect("written");
        }
        run(&mut stack, &dir, "reload");
        let reply = run(&mut stack, &dir, "import all");
        assert!(reply.iter().all(|l| !l.contains("warning")), "{reply:#?}");
        // A new start reads them like the shipped files: no line about a key.
        let mut again = started(&dir);
        let warned: Vec<&String> =
            again.host.log.iter().filter(|(level, _)| *level == Level::Warn).map(|(_, l)| l).collect();
        assert_eq!(warned, Vec::<&String>::new());
        assert_eq!(again.state.borrow().core.settings().language, "pl");
        assert_eq!(header(&again)[0], json!("a \\<b>"));
        let designs = again.state.borrow().core.section("tablist.toml").map(|s| s["designs"].clone());
        assert_eq!(designs, Some(json!([{ "when": "slow", "header": ["x"] }])));
        let reply = run(&mut again, &dir, "reload");
        assert_eq!(reply.len(), 1, "{reply:#?}");
    }
}
