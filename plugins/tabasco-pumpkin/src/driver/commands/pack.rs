//! `/ui pack`: the pack of the images in `images/`,
//! written to `pack/tabasco.zip` and loose to `pack/files/`, and the
//! three keys that make Pumpkin offer it to every player who joins. Pumpkin
//! sends it in the configuration phase by itself; the plugin calls nothing
//! for it.

use std::path::Path;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::{Click, Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::{Args, Style};
use tabasco_core::config::format;
use tabasco_core::pack;

use super::Run;
use crate::driver::files;
use crate::driver::host::{Host, Level};
use crate::driver::state::{Shared, with};

pub fn sub() -> Sub<Run> {
    Sub::new("pack", "pack", Run::Pack).description("pack-description").details("pack-details")
}

/// Builds and writes the pack; the reply names the first problem, the log all of them.
pub fn reply(lang: &Lang, state: &Shared, host: &mut impl Host, dir: &Path) -> Text {
    let error = |key: &str, why: String| style::error(lang, key, &Args::new().arg(style::value(why)));
    let images = match files::images(dir) {
        Ok(images) if images.is_empty() => return style::error(lang, "pack-none", &Args::new()),
        Ok(images) => images,
        Err(e) => return error("pack-unreadable", e.to_string()),
    };
    // The characters the texts show, a new image with the first free one.
    let (glyphs, kept) = files::glyphs(dir);
    for problem in &kept {
        host.log(Level::Warn, &format!("TabascoUI: {problem}"));
    }
    let built = match pack::build(&images, &glyphs) {
        Ok(built) => built,
        Err(problems) => {
            for problem in &problems {
                host.log(Level::Warn, &format!("TabascoUI: {problem}"));
            }
            let mut text = error("pack-refused", problems.first().cloned().unwrap_or_default());
            if problems.len() > 1 {
                text.extend(style::error(lang, "reload-more", &Args::new().arg(problems.len() - 1)));
            }
            return text;
        }
    };
    if let Err(e) = files::write_pack(dir, &built) {
        return error("pack-unwritable", e.to_string());
    }
    for warning in &built.warnings {
        host.log(Level::Warn, &format!("TabascoUI: {warning}"));
    }
    let mut text = style::success(lang, "pack-written", &Args::new().arg(images.len()).arg(style::value(&built.sha1)));
    if !built.warnings.is_empty() {
        text.extend(style::warn(lang, "reload-warnings", &Args::new().arg(built.warnings.len())));
    }
    let url = with(state, host, |s| s.core.settings().resource_pack.url.trim().to_string()).unwrap_or_default();
    if url.is_empty() {
        text.extend(style::warn(lang, "pack-no-url", &Args::new()));
        return text;
    }
    text.extend(style::info(lang, "pack-paste", &Args::new()));
    // As written, without a prefix; a click copies all three.
    let lines = format::pumpkin_pack(&url, &built.sha1);
    let all = lines.join("\n");
    for line in lines {
        text.push(Line::from(Segment::new(line, Style::default())).on_click(Click::Copy(all.clone())));
    }
    text.extend(style::warn(lang, "pack-forced", &Args::new()));
    text
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    use pumbo_text::{Color, Component, Content, NamedColor};
    use serde_json::{Value, json};
    use tabasco_core::config::format;
    use tabasco_core::pack::{self, Pack};

    use crate::driver::commands::{self, Sender};
    use crate::driver::{files, lifecycle};
    use crate::testing::block_on;
    use crate::testing::scenario::Stack;

    const URL: &str = "https://example.com/packs/tabasco.zip";

    /// `images/<name>.png`: the header of a PNG of 8 × 8 in `color_type`, all `/ui pack` reads.
    fn add(dir: &Path, name: &str, color_type: u8) {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend([0, 0, 0, 8, 0, 0, 0, 8, 8, color_type, 0, 0, 0, 0, 0, 0, 0]);
        fs::write(dir.join("images").join(format!("{name}.png")), png).expect("written");
    }

    /// A data folder of its own for a test, with `config.toml` and the images `names`.
    fn folder(name: &str, config: &str, names: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tabasco-pack-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("images")).expect("a folder");
        fs::write(dir.join("config.toml"), config).expect("written");
        for name in names {
            add(&dir, name, 6);
        }
        dir
    }

    /// The plugin as it starts with the files of `dir`.
    fn started(dir: &Path) -> Stack {
        let mut stack = Stack::new();
        lifecycle::start(&stack.state, &mut stack.host, dir);
        stack
    }

    /// `/ui pack` from the console: the reply, line by line.
    fn run(stack: &mut Stack, dir: &Path) -> Vec<String> {
        let lang = crate::driver::lang("en");
        let allowed = |_: &str| true;
        let sender = Sender { lang: &lang, console: true, allowed: &allowed, dir, player: None };
        let reply = block_on(commands::run(&["pack".to_string()], &sender, &stack.state, &mut stack.host));
        reply.plain().lines().map(String::from).collect()
    }

    /// The pack the images of `dir` make now, with the characters the folder keeps.
    fn built(dir: &Path) -> Pack {
        pack::build(&files::images(dir).expect("the images"), &files::glyphs(dir).0).expect("a pack")
    }

    /// The keys for `pumpkin.toml` in a reply, read as TOML.
    fn keys(reply: &[String]) -> Value {
        let lines = reply.iter().filter(|l| ["enabled =", "url =", "sha1 ="].iter().any(|key| l.starts_with(key)));
        format::parse(&lines.cloned().collect::<Vec<_>>().join("\n")).expect("TOML")
    }

    fn archive(dir: &Path) -> Vec<u8> {
        fs::read(dir.join("pack/tabasco.zip")).expect("the pack")
    }

    /// Every file under `dir`, by its path from there with `/`.
    fn loose(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(dir).expect("a folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    walk(root, &path, out);
                } else {
                    let parts = path.strip_prefix(root).expect("inside").components();
                    let name: Vec<String> = parts.map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                    out.insert(name.join("/"), fs::read(&path).expect("a file"));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out
    }

    /// The part of a component whose own text is `text`.
    fn part<'a>(c: &'a Component, text: &str) -> Option<&'a Component> {
        let own = matches!(&c.content, Content::Text(t) if t == text);
        if own { Some(c) } else { c.extra.iter().find_map(|child| part(child, text)) }
    }

    #[test]
    fn pack_command_prints_enabled_url_and_sha1() {
        let dir = folder("prints", &format!("[resource-pack]\nurl = \"{URL}\"\n"), &["coin", "logo"]);
        fs::write(dir.join("tablist.toml"), "header = [\"<img:logo> hi\"]\n").expect("written");
        let mut stack = started(&dir);
        // The images of the folder reach the texts: `logo` has the second character.
        let alfa = stack.host.join("Alfa");
        stack.calm();
        let glyph = part(&stack.host.client(alfa).header, "\u{E001}").map(|c| (c.style.font.clone(), c.style.color));
        assert_eq!(glyph, Some((Some("tabasco:img".into()), Some(Color::Named(NamedColor::White)))));
        let reply = run(&mut stack, &dir);
        let first = built(&dir);
        assert_eq!(archive(&dir), first.archive);
        assert_eq!(keys(&reply), json!({ "enabled": true, "url": URL, "sha1": first.sha1 }), "{reply:#?}");
        // Another image: another pack, and the lines name its SHA-1.
        add(&dir, "apple", 6);
        let reply = run(&mut stack, &dir);
        let second = built(&dir);
        assert_ne!(first.sha1, second.sha1);
        assert_eq!(archive(&dir), second.archive);
        assert_eq!(keys(&reply)["sha1"], json!(second.sha1), "{reply:#?}");
        // Without an address the pack is written, and the reply names the key in place of the lines.
        let dir = folder("no-address", "", &["coin"]);
        let mut stack = started(&dir);
        let reply = run(&mut stack, &dir);
        assert_eq!(archive(&dir), built(&dir).archive);
        assert_eq!(keys(&reply), json!({}), "{reply:#?}");
        assert!(reply.iter().any(|l| l.contains("resource-pack.url")), "{reply:#?}");
    }

    #[test]
    fn pack_uses_the_characters_of_the_file() {
        let dir = folder("characters", &format!("[resource-pack]\nurl = \"{URL}\"\n"), &["coin", "logo"]);
        fs::write(dir.join("tablist.toml"), "header = [\"<img:coin><img:logo>\"]\n").expect("written");
        let mut stack = started(&dir);
        let alfa = stack.host.join("Alfa");
        stack.calm();
        assert_eq!(stack.host.client(alfa).header.plain_text(), "\u{E000}\u{E001}");
        // A new image first in order: the others keep their characters in the texts and in the pack.
        add(&dir, "apple", 6);
        let lang = crate::driver::lang("en");
        let allowed = |_: &str| true;
        let sender = Sender { lang: &lang, console: true, allowed: &allowed, dir: &dir, player: None };
        block_on(commands::run(&["reload".to_string()], &sender, &stack.state, &mut stack.host));
        stack.calm();
        assert_eq!(stack.host.client(alfa).header.plain_text(), "\u{E000}\u{E001}");
        run(&mut stack, &dir);
        let font = fs::read(dir.join("pack/files/assets/tabasco/font/img.json")).expect("the font");
        let font: Value = serde_json::from_slice(&font).expect("JSON");
        let chars: BTreeMap<String, Value> = font["providers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| (p["file"].as_str().unwrap_or_default().to_string(), p["chars"][0].clone()))
            .collect();
        let wanted = [("apple", "\u{E002}"), ("coin", "\u{E000}"), ("logo", "\u{E001}")]
            .map(|(name, glyph)| (format!("tabasco:img/{name}.png"), json!(glyph)));
        assert_eq!(chars, BTreeMap::from(wanted));
        let file: Value =
            serde_json::from_slice(&fs::read(dir.join("pack/glyphs.json")).expect("the file")).expect("JSON");
        assert_eq!(file, json!({ "apple": "E002", "coin": "E000", "logo": "E001" }));
    }

    #[test]
    fn pack_command_warns_about_forced_packs() {
        let dir = folder("forced", &format!("[resource-pack]\nurl = \"{URL}\"\n"), &["coin"]);
        let mut stack = started(&dir);
        let reply = run(&mut stack, &dir);
        let warning = reply.iter().position(|l| l.contains("force = true") && l.contains("kicks"));
        let lines = reply.iter().position(|l| l.starts_with("sha1 ="));
        assert!(lines.is_some() && warning > lines, "the warning follows the lines: {reply:#?}");
    }

    #[test]
    fn loose_files_match_the_archive() {
        let dir = folder("loose", "", &[]);
        let mut stack = started(&dir);
        let reply = run(&mut stack, &dir);
        assert!(reply.iter().any(|l| l.contains("no PNG file")), "{reply:#?}");
        assert!(!dir.join("pack/tabasco.zip").exists() && !dir.join("pack/files").exists(), "nothing written");
        add(&dir, "coin", 6);
        add(&dir, "logo", 6);
        run(&mut stack, &dir);
        // An image less: its file goes from `pack/files/` too.
        fs::remove_file(dir.join("images/logo.png")).expect("removed");
        run(&mut stack, &dir);
        let wanted = built(&dir);
        let files: BTreeMap<String, Vec<u8>> = wanted.files.iter().cloned().collect();
        assert_eq!(loose(&dir.join("pack/files")), files);
        assert_eq!(archive(&dir), wanted.archive);
        // A broken image: the reply names it, and the pack stays as it was.
        add(&dir, "photo", 2);
        let reply = run(&mut stack, &dir);
        assert!(reply.iter().any(|l| l.contains("images/photo.png")), "{reply:#?}");
        assert_eq!((loose(&dir.join("pack/files")), archive(&dir)), (files, wanted.archive));
    }
}
