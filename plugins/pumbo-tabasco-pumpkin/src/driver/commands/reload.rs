//! `/ui reload`: the files as they are now, applied whole or not at all.

use std::cell::RefCell;
use std::path::Path;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use pumbo_tabasco_core::api::config::Problem;
use pumbo_tabasco_core::config::commit::CONFIG;
use pumbo_tabasco_core::config::types::COMMAND;

use super::Run;
use crate::driver::files::{self, SHIPPED};
use crate::driver::host::{Host, Level};
use crate::driver::state::{State, with};

pub fn sub() -> Sub<Run> {
    Sub::new("reload", "reload", Run::Reload).description("reload-description")
}

/// The reply names the first problem with its file and key; the log has all.
pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host, dir: &Path) -> Text {
    let reload = |s: &mut State| {
        let mut result = files::reload(dir, SHIPPED, &mut s.core);
        // The commands stay as registered at the start.
        if let Ok((summary, log)) = &mut result
            && s.core.settings().commands.registered().0 != s.aliases
        {
            let now: Vec<String> =
                std::iter::once(COMMAND).chain(s.aliases.iter().map(String::as_str)).map(|n| format!("/{n}")).collect();
            let message = format!("the new list applies after a server restart; until then: {}", now.join(" "));
            let warning =
                Problem { file: CONFIG.into(), key: "commands.aliases".into(), message, line: None, warning: true };
            log.push((Level::Warn, format!("PumboTabasco: {warning}")));
            summary.warnings.push(warning);
        }
        // PumpkinPIE and PumboPerms of another protocol get another try.
        s.links.pie.reset();
        s.links.perms.reset();
        result
    };
    let Some(result) = with(state, host, reload) else {
        return style::error(lang, "command-error", &Args::new());
    };
    match result {
        Ok((summary, log)) => {
            for (level, line) in log {
                host.log(level, &line);
            }
            let mut text = style::success(lang, "command-reloaded", &Args::new());
            if !summary.warnings.is_empty() {
                text.lines.extend(style::warn(lang, "reload-warnings", &Args::new().arg(summary.warnings.len())).lines);
            }
            text
        }
        Err(problems) => refused(lang, host, "command-reload-failed", &problems),
    }
}

/// A set of files refused: every problem goes to the log, the reply (the
/// message `key`) names the first error and counts the rest.
pub fn refused(lang: &Lang, host: &mut impl Host, key: &str, problems: &[Problem]) -> Text {
    for problem in problems {
        host.log(Level::Warn, &format!("PumboTabasco: {problem}"));
    }
    let errors: Vec<_> = problems.iter().filter(|p| !p.warning).collect();
    let first = errors.first().map(|p| p.to_string()).unwrap_or_default();
    let mut text = style::error(lang, key, &Args::new().arg(style::value(first)));
    if errors.len() > 1 {
        text.lines.extend(style::error(lang, "reload-more", &Args::new().arg(errors.len() - 1)).lines);
    }
    text
}
