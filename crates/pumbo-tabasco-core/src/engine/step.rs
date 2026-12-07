//! One step of the core: events in, the next piece of work out.

use super::Core;
use crate::api::Step;
use crate::view::Op;

impl Core {
    /// Takes in the queued events, then gives the next piece of work that
    /// fits `budget_us`. `ask_extensions` is false in a run from an event
    /// handler, which must not ask other plugins.
    pub fn step(&mut self, now_ms: u64, budget_us: u32, ask_extensions: bool) -> Step {
        let before = std::mem::replace(&mut self.clock_ms, now_ms);
        // Marks made by the events carry their time (`/ui cpu`).
        self.view.now_ms = now_ms;
        while let Some(event) = self.events.pop_front() {
            self.take_in(event, now_ms);
        }
        // A new frame of an animation asks for the renders of the texts that show it.
        self.animate(before);
        self.view.tick(&self.roster, now_ms);
        // Renders take turns with the rest of the work, with half of the
        // time while operations wait; a step that rendered gives no operation.
        let renders = budget_us > 0 && !self.to_render.is_empty();
        if renders && !self.rendered {
            let share = if self.view.marks.is_empty() { budget_us } else { budget_us / 2 };
            self.last_renders = self.render_waiting(share);
            self.rendered = true;
            return Step::Apply(Vec::new());
        }
        self.rendered = false;
        // Questions and operations take turns while both wait; a run from a
        // handler sends first images before it asks anything (A §3.7).
        let first = !ask_extensions && self.view.first_waits();
        let turn = !first && (!self.fetched || self.view.marks.is_empty());
        if turn && let Some((ticket, requests)) = self.fetch(now_ms, budget_us, ask_extensions) {
            self.fetched = true;
            return Step::Fetch { ticket, requests };
        }
        self.fetched = false;
        let ops = self.view.serve(&self.roster, budget_us);
        match ops.is_empty() {
            // Renders wait: the next step makes them.
            true if renders => Step::Apply(ops),
            true => Step::Idle,
            false => Step::Apply(ops),
        }
    }

    /// The server took `us` for `count` operations of each kind
    /// ([`crate::view::Op::kind`]) in a run: what portions plan with follows.
    pub fn learn_ops(&mut self, measured: &[(usize, u32, u64)]) {
        for (kind, count, us) in measured {
            self.view.learn(*kind, *count, *us);
        }
    }

    /// The renders that wait, then the operations of one portion of the view
    /// that fit `budget_us`.
    pub fn serve(&mut self, budget_us: u32) -> Vec<Op> {
        if budget_us > 0 {
            self.render_waiting(budget_us);
        }
        self.view.serve(&self.roster, budget_us)
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use crate::api::{Edition, GameMode, Player, PlayerEvent, Step};
    use crate::engine::Core;

    #[test]
    fn step_without_work_is_idle() {
        let mut core = Core::default();
        assert_eq!(core.step(0, 2_000, true), Step::Idle);
        core.event(PlayerEvent::Join(Player {
            uuid: Uuid(1),
            name: "Alfa".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
        assert_eq!(core.step(50, 2_000, false), Step::Idle);
        assert_eq!(core.roster().len(), 1);
    }

    #[test]
    fn handler_run_sends_a_first_image_before_it_asks() {
        use crate::api::ValueReply;
        use crate::api::config::Candidate;
        use crate::modules::tablist::Tablist;
        use crate::view::Op;

        let player = |name: &str, uuid: u128| Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        // Alfa sees the header; at 1.5 s its value is due again and Beta joins.
        let ready = || {
            let mut core = Core::new(crate::api::Caps::pumpkin(), vec![Box::new(Tablist::default())]);
            let file = "header = [\"Online %server_online%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
            core.commit(Candidate::from_texts([("tablist.toml".to_string(), file.to_string())])).expect("a good file");
            core.event(PlayerEvent::Join(player("Alfa", 1)));
            loop {
                match core.step(0, u32::MAX, true) {
                    Step::Fetch { ticket, requests } => {
                        core.values(ticket, vec![ValueReply::Value("1".into()); requests.len()], 0);
                    }
                    Step::Apply(_) => {}
                    Step::Idle => break,
                }
            }
            core.event(PlayerEvent::Join(player("Beta", 2)));
            core
        };
        // The run of the handler of the join sends Beta his header first.
        let step = ready().step(1_500, 500, false);
        assert!(
            matches!(&step, Step::Apply(ops) if ops.iter().any(|op| matches!(op, Op::HeaderFooter { .. }))),
            "{step:?}"
        );
        // The tick task still asks in its turn.
        assert!(matches!(ready().step(1_500, 500, true), Step::Fetch { .. }));
    }

    #[test]
    fn events_enter_in_every_step() {
        use crate::api::{Module, ModuleIn, ModuleOut, Object, Scope, Text};
        use crate::view::Op;

        /// Puts one header for everyone at every join.
        #[derive(Debug)]
        struct Header;
        impl Module for Header {
            fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
                if let (ModuleIn::Player(crate::api::PlayerChange::Joined { .. }), Ok(text)) =
                    (message, Text::new("Head"))
                {
                    out.push(ModuleOut::Put {
                        object: Object::HeaderFooter { header: text.clone(), footer: text },
                        scope: Scope::Global,
                    });
                }
            }
        }
        let player = |name: &str, uuid: u128| Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        let mut core = Core::new(crate::api::Caps::pumpkin(), vec![Box::new(Header)]);
        core.event(PlayerEvent::Join(player("Alfa", 1)));
        core.event(PlayerEvent::Join(player("Beta", 2)));
        // A step without time still takes every event in.
        core.step(0, 0, true);
        assert_eq!(core.roster().len(), 2);
        assert_eq!(core.serve(0), []);
        // Work waits, and the next event comes in all the same.
        core.event(PlayerEvent::Join(player("Gamma", 3)));
        core.step(50, 0, true);
        assert_eq!(core.roster().len(), 3);
        let headers = core.serve(u32::MAX).into_iter().filter(|op| matches!(op, Op::HeaderFooter { .. })).count();
        assert_eq!(headers, 3);
    }
}
