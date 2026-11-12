//! What a 26.3 client takes from a server inside a text component. A field
//! that breaks one of these rules makes the client drop the connection, so
//! every rule names the client code it comes from.

use pumbo_text::{ClickEvent, Component, Content, HoverEvent};

use super::uri;

/// Rendered text above this size is refused (packet frame).
pub const MAX_BYTES: usize = 8 * 1024;
/// Hover texts inside hover texts, at most (NBT depth of the packet; the
/// parser of `pumbo-text` stops at the same depth).
pub const MAX_HOVER_DEPTH: usize = 8;
/// Longest command of `run_command` and `suggest_command`.
pub const MAX_COMMAND_CHARS: usize = 256;

/// A click action with its value as written in a tag.
pub fn click_ok(action: &str, value: &str) -> bool {
    match action {
        // `ExtraCodecs.UNTRUSTED_URI`.
        "open_url" => uri::accepted(value),
        // `ClickEvent.Action.OPEN_FILE`: `allowFromServer = false`.
        "open_file" => false,
        "run_command" | "suggest_command" => command_ok(value),
        // `ExtraCodecs.POSITIVE_INT`; a value that is no number is no tag at all.
        "change_page" => value.trim().parse::<i32>().ok().is_none_or(|page| page >= 1),
        _ => true,
    }
}

/// A link a player may make clickable: the rule of `open_url`
/// ([`uri::accepted`]); any other word stays text.
pub fn link_ok(link: &str) -> bool {
    uri::accepted(link)
}

/// A character of the private use areas (U+E000–U+F8FF, planes 15 and 16).
/// A client takes it, but servers draw rank badges and logos with these in
/// the default font, so text a player writes keeps them only with
/// `pumbotabasco:chat.format`.
pub fn private_use(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
}

/// `ExtraCodecs.CHAT_STRING`: every character passes
/// `StringUtil.isAllowedChatCharacter` (no `§`, nothing below 32, no 127).
pub fn command_ok(command: &str) -> bool {
    command.chars().count() <= MAX_COMMAND_CHARS && command.chars().all(|c| c != '§' && c >= ' ' && c != '\u{7f}')
}

/// `FontDescription.Resource`: an `Identifier`, `[a-z0-9_.-]` before the
/// colon and `[a-z0-9_.-/]` after it; both parts must be there when the colon is.
pub fn font_ok(font: &str) -> bool {
    let (namespace, path) = font.split_once(':').unwrap_or(("minecraft", font));
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-');
    !namespace.is_empty()
        && !path.is_empty()
        && namespace.bytes().all(plain)
        && path.bytes().all(|b| plain(b) || b == b'/')
}

/// The whole component, hover texts included.
pub fn check(c: &Component) -> Result<(), String> {
    check_at(c, 0)
}

fn check_at(c: &Component, depth: usize) -> Result<(), String> {
    if depth > MAX_HOVER_DEPTH {
        return Err(format!("hover texts nested deeper than {MAX_HOVER_DEPTH}"));
    }
    if !matches!(c.content, Content::Text(_)) {
        return Err("content other than text".into());
    }
    match &c.style.click_event {
        None | Some(ClickEvent::CopyToClipboard(_)) => {}
        Some(ClickEvent::OpenUrl(link)) if uri::accepted(link) => {}
        Some(ClickEvent::RunCommand(command) | ClickEvent::SuggestCommand(command)) if command_ok(command) => {}
        Some(ClickEvent::ChangePage(page)) if *page >= 1 => {}
        Some(other) => return Err(format!("click event the client refuses: {other:?}")),
    }
    if let Some(font) = &c.style.font
        && !font_ok(font)
    {
        return Err(format!("font that is no identifier: {font:?}"));
    }
    match &c.style.hover_event {
        None => {}
        Some(HoverEvent::ShowText(t)) => check_at(t, depth + 1)?,
        Some(other) => return Err(format!("hover event other than text: {other:?}")),
    }
    c.extra.iter().try_for_each(|child| check_at(child, depth))
}
