//! `commit`: the one way a configuration replaces the running one, at the
//! start, on `/ui reload` and on `/ui import`.

use std::collections::BTreeMap;

use serde_json::Value;

use super::Core;
use crate::api::ModuleIn;
use crate::api::config::{Candidate, Problem, Summary};
use crate::config::commit::check;
use crate::config::schema;
use crate::config::types::Settings;

impl Core {
    /// Checks the whole candidate first and applies it only when nothing in
    /// it is an error; otherwise the running configuration stays as it was.
    pub fn commit(&mut self, candidate: Candidate) -> Result<Summary, Vec<Problem>> {
        let checked = check(&candidate, &self.modules)?;
        self.settings = checked.settings;
        self.templates = checked.templates;
        self.derived = checked.derived;
        // Every render comes again, so the renders of moving gradients set it again.
        self.moving.set(false);
        // The modules state everything again into a new state; clients keep
        // what they show until it is complete.
        self.view.begin(&self.roster);
        let files = self.modules.iter().map(|m| m.file());
        self.sections = files.zip(&checked.sections).filter_map(|(f, s)| Some((f?, s.clone()))).collect();
        for (i, section) in checked.sections.into_iter().enumerate() {
            self.tell(Some(i), ModuleIn::Configure(section));
        }
        // A client switches once the renders it shows have their values.
        self.switch_ready();
        self.retake_rights();
        // Values nothing watches any more go; the others keep what they know.
        self.values.sweep();
        let settings = &self.settings;
        self.values.retune(|p| crate::values::interval_ms(settings, p));
        self.running = candidate;
        Ok(Summary { warnings: checked.warnings })
    }

    /// The check of [`Core::commit`] alone: nothing changes.
    pub fn check(&self, candidate: &Candidate) -> Result<Summary, Vec<Problem>> {
        check(candidate, &self.modules).map(|checked| Summary { warnings: checked.warnings })
    }

    /// The candidate of the running configuration: what the last commit applied.
    pub fn running(&self) -> &Candidate {
        &self.running
    }

    /// The schema of every config file.
    pub fn schemas(&self) -> BTreeMap<String, Value> {
        schema::files(&self.modules)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use proptest::prelude::*;
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};
    use serde_json::Value;

    use crate::api::config::{Candidate, Problem, read_tree};
    use crate::api::{Caps, Module, ModuleIn, ModuleOut, Step};
    use crate::engine::Core;

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
    #[serde(default)]
    struct LinesConfig {
        header: Vec<String>,
    }

    /// A module with one file of header lines, all of them templates.
    #[derive(Debug, Default)]
    struct Lines {
        configured: Arc<Mutex<Option<LinesConfig>>>,
    }

    impl Module for Lines {
        fn file(&self) -> Option<&'static str> {
            Some("lines.toml")
        }

        fn templates(&self, section: &Value) -> Vec<(String, String)> {
            let lines = read_tree::<LinesConfig>("lines.toml", section).map(|(c, _)| c.header).unwrap_or_default();
            lines.into_iter().enumerate().map(|(i, line)| (format!("header[{i}]"), line)).collect()
        }

        fn check(&self, section: &Value) -> Vec<Problem> {
            match read_tree::<LinesConfig>("lines.toml", section) {
                Ok((_, warnings)) => warnings,
                Err(problems) => problems,
            }
        }

        fn handle(&mut self, message: &ModuleIn, _: &mut Vec<ModuleOut>) {
            if let ModuleIn::Configure(section) = message {
                let read = read_tree::<LinesConfig>("lines.toml", section);
                *self.configured.lock().unwrap() = Some(read.map(|(c, _)| c).unwrap_or_default());
            }
        }
    }

    fn core() -> (Core, Arc<Mutex<Option<LinesConfig>>>) {
        let lines = Lines::default();
        let configured = lines.configured.clone();
        (Core::new(Caps::pumpkin(), vec![Box::new(lines)]), configured)
    }

    fn candidate(files: &[(&str, &str)]) -> Candidate {
        Candidate::from_texts(files.iter().map(|(file, text)| (file.to_string(), text.to_string())))
    }

    fn errors(result: Result<crate::api::config::Summary, Vec<Problem>>) -> Vec<Problem> {
        match result {
            Ok(summary) => panic!("applied: {summary:?}"),
            Err(problems) => problems.into_iter().filter(|p| !p.warning).collect(),
        }
    }

    #[test]
    fn failed_commit_changes_nothing() {
        let (mut core, configured) = core();
        core.commit(candidate(&[("config.toml", "language = \"pl\"\n"), ("lines.toml", "header = [\"&6Hi\"]\n")]))
            .expect("a good candidate");
        let before = configured.lock().unwrap().clone();
        let bad = candidate(&[("config.toml", "language = \"en\"\n"), ("lines.toml", "header = [\"%x_y@lobby%\"]\n")]);
        assert_eq!(errors(core.commit(bad)).len(), 1);
        assert_eq!(core.settings().language, "pl");
        assert_eq!(*configured.lock().unwrap(), before);
    }

    #[test]
    fn template_that_does_not_compile_is_refused() {
        let (mut core, configured) = core();
        let problems = errors(core.commit(candidate(&[("lines.toml", "header = [\"ok\", \"%rank@survival%\"]\n")])));
        assert_eq!(
            problems.iter().map(|p| (p.file.as_str(), p.key.as_str())).collect::<Vec<_>>(),
            [("lines.toml", "header[1]")]
        );
        assert_eq!(*configured.lock().unwrap(), None);
    }

    #[test]
    fn missing_reference_is_refused() {
        let (mut core, _) = core();
        let lines = ("lines.toml", "header = [\"%animation:welcome% %condition:slow%\"]\n");
        let problems = errors(core.commit(candidate(&[lines])));
        let messages: Vec<&str> = problems.iter().map(|p| p.message.as_str()).collect();
        assert_eq!(problems.len(), 2, "{messages:?}");
        assert!(messages.iter().any(|m| m.contains("animations.toml")), "{messages:?}");
        let animations = ("animations.toml", "[welcome]\ninterval-ms = 150\nframes = [\"a\"]\n");
        let conditions = ("conditions.toml", "[slow]\nconditions = [\"%x_y% = 1\"]\n");
        assert!(core.commit(candidate(&[lines, animations, conditions])).is_ok());
    }

    #[test]
    fn rejected_markup_is_reported_with_file_and_key() {
        let (mut core, configured) = core();
        let lines = ("lines.toml", "header = [\"ok\", \"<click:open_file:/etc/passwd>see\"]\n");
        let summary = core.commit(candidate(&[lines])).expect("a warning only");
        let warning = summary.warnings.first().expect("a warning");
        assert_eq!((warning.file.as_str(), warning.key.as_str()), ("lines.toml", "header[1]"));
        assert!(warning.message.contains("open_file"), "{}", warning.message);
        assert!(configured.lock().unwrap().is_some());
    }

    #[test]
    fn one_changed_line_is_one_operation_per_viewer() {
        use crate::modules::tablist::Tablist;
        use crate::view::Op;

        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let tablist = |line: &str| {
            candidate(&[(
                "tablist.toml",
                &format!("header = [\"A\", \"{line}\"]\nfooter = []\nname = \"{{name}}\"\nsort-by = \"\"\n"),
            )])
        };
        core.commit(tablist("B")).expect("a good file");
        for (i, name) in ["Alfa", "Beta", "Gamma"].into_iter().enumerate() {
            core.event(crate::api::PlayerEvent::Join(crate::api::Player {
                uuid: pumbo_common::id::Uuid(i as u128 + 1),
                name: name.into(),
                edition: crate::api::Edition::Java,
                world: "minecraft:overworld".into(),
                game_mode: crate::api::GameMode::Survival,
            }));
        }
        core.step(0, u32::MAX, true);
        core.commit(tablist("C")).expect("a good file");
        let Step::Apply(ops) = core.step(50, u32::MAX, true) else { panic!("nothing to send") };
        assert_eq!(ops.len(), 3, "{ops:?}");
        assert!(
            ops.iter().all(|op| matches!(op, Op::HeaderFooter { header, .. } if header.plain() == "A\nC")),
            "{ops:?}"
        );
    }

    #[test]
    fn switched_off_feature_takes_its_objects_away() {
        use crate::modules::tablist::Tablist;
        use crate::view::Op;

        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(candidate(&[(
            "tablist.toml",
            "header = [\"A\"]\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n",
        )]))
        .expect("a good file");
        core.event(crate::api::PlayerEvent::Join(crate::api::Player {
            uuid: pumbo_common::id::Uuid(1),
            name: "Alfa".into(),
            edition: crate::api::Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: crate::api::GameMode::Survival,
        }));
        core.step(0, u32::MAX, true);
        core.commit(candidate(&[("config.toml", "[features]\ntablist = false\n")])).expect("a good file");
        let Step::Apply(ops) = core.step(50, u32::MAX, true) else { panic!("nothing to send") };
        let header = ops.iter().any(|op| matches!(op, Op::HeaderFooter { header, .. } if header.plain().is_empty()));
        let name = ops.iter().any(|op| matches!(op, Op::TabName { name: None, .. }));
        assert!(header && name, "{ops:?}");
    }

    proptest! {
        /// Whatever a commit takes in, the modules take in too.
        #[test]
        fn configure_after_check_cannot_fail(
            header in prop::sample::select(vec!["[\"a\"]", "[]", "\"text\"", "5", "[\"%x_y%\", \"&6b\"]", "[\"%q@w%\"]", "[1, 2]"]),
            extra in prop::sample::select(vec!["", "colour = 1\n", "[more]\nx = 1\n"]),
        ) {
            let (mut core, configured) = core();
            let text = format!("header = {header}\n{extra}");
            let result = core.commit(candidate(&[("lines.toml", &text)]));
            let applied = configured.lock().unwrap().clone();
            match result {
                Ok(_) => {
                    let (wanted, _) = read_tree::<LinesConfig>("lines.toml", &crate::config::format::parse(&text).expect("a tree"))
                        .expect("read as the check read it");
                    prop_assert_eq!(applied, Some(wanted));
                }
                Err(_) => prop_assert_eq!(applied, None),
            }
        }
    }
}
