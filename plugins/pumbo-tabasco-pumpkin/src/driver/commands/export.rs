//! `/ui export`: the running configuration as one document in `export/`
//! (`ARCHITEKTURA` §8.5), with the schema of every file and the names and
//! SHA-1 of the images; the images stay in `images/`.

use std::cell::RefCell;
use std::path::Path;

use pumbo_common::clock;
use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use pumbo_tabasco_core::config::export;

use super::{Run, reload};
use crate::driver::files;
use crate::driver::host::Host;
use crate::driver::state::{State, with};

pub fn sub() -> Sub<Run> {
    Sub::new("export", "export", Run::Export).description("export-description").details("export-details")
}

pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host, dir: &Path) -> Text {
    let failed = |why: String| style::error(lang, "export-failed", &Args::new().arg(style::value(why)));
    let images = match files::images(dir) {
        Ok(images) => images,
        Err(e) => return failed(format!("images/: {e}")),
    };
    let version = env!("CARGO_PKG_VERSION");
    let document = with(state, host, |s| export::document(s.core.running(), &s.core.schemas(), version, &images));
    let document = match document {
        None => return style::error(lang, "command-error", &Args::new()),
        Some(Err(problems)) => return reload::refused(lang, host, "export-failed", &problems),
        Some(Ok(document)) => document,
    };
    match files::write_export(dir, &document, clock::now_ms()) {
        Ok(path) => style::success(lang, "export-written", &Args::new().arg(style::value(path))),
        Err(e) => failed(e.to_string()),
    }
}
