//! Renders in a queue under the budget. A new frame of an animation and a
//! changed value ask for a render; a step makes as many as fit its time, the
//! oldest first. A render shows the frame of the time it is made, so under
//! load the frames in between are skipped instead of the tick running late.

use std::collections::VecDeque;

use super::Core;
use super::values::WatchKey;
use crate::api::{ModuleIn, PlayerId, Scope};

/// What a render costs before anything was measured, in microseconds.
pub const RENDER_US: u32 = 20;

/// The frames of animations since the start, for `/ui cpu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Frames {
    /// Renders a new frame asked for.
    pub asked: u64,
    /// Of those, the ones a render still waiting took in: frames nobody saw.
    pub dropped: u64,
    /// Renders that wait now, and how long the oldest one has waited.
    pub waiting: usize,
    pub oldest_ms: u64,
}

impl Core {
    /// Asks for the render of watch `at` in `scope`; one that waits already
    /// keeps its place.
    pub(super) fn ask_render(&mut self, at: WatchKey, scope: Scope) {
        if self.render_at.contains_key(&(at, scope)) {
            return;
        }
        self.render_seq += 1;
        self.render_at.insert((at, scope), self.render_seq);
        self.to_render.insert(self.render_seq, (at, scope, self.clock_ms));
    }

    /// Makes the render waiting under `number`.
    fn make(&mut self, number: u64, out: &mut VecDeque<(Option<usize>, ModuleIn)>) {
        let Some((at, scope, _)) = self.to_render.remove(&number) else { return };
        self.render_at.remove(&(at, scope));
        if let Some(watch) = self.watches.get(&at).filter(|watch| self.renders_in(at, watch, scope))
            && let Some(given) = self.give(watch, at.1, scope)
        {
            out.push_back((Some(at.0), given));
        }
    }

    /// Makes now the renders that wait for `player`: what a message of his
    /// shows cannot wait for the next step.
    pub(super) fn render_for(&mut self, player: PlayerId) {
        let his = |scope: &Scope| matches!(scope, Scope::Target(p) | Scope::Viewer(p) if *p == player);
        let numbers: Vec<u64> =
            self.to_render.iter().filter(|(_, (_, scope, _))| his(scope)).map(|(n, _)| *n).collect();
        let mut out = VecDeque::new();
        for number in numbers {
            self.make(number, &mut out);
        }
        self.deliver(out);
    }

    /// Makes the renders that wait, the oldest first, as many as `budget_us`
    /// holds by the cost learnt and at least one; how many it made.
    pub(super) fn render_waiting(&mut self, budget_us: u32) -> u32 {
        let most = (budget_us / self.render_us.max(1)).max(1);
        let mut out = VecDeque::new();
        let mut made = 0;
        while made < most {
            let Some(number) = self.to_render.first_key_value().map(|(number, _)| *number) else { break };
            self.make(number, &mut out);
            made += 1;
        }
        self.deliver(out);
        if self.to_render.is_empty() && self.view.switching() {
            self.switch_ready();
        }
        made
    }

    /// The last step took `us` by the clock of the platform: the cost of a
    /// render moves half way to what the renders of that step took.
    pub fn spent(&mut self, us: u32) {
        if let Some(each) = us.checked_div(std::mem::take(&mut self.last_renders)) {
            self.render_us = (self.render_us.saturating_add(each) / 2).max(1);
        }
    }

    /// Renders that wait.
    pub fn renders_waiting(&self) -> usize {
        self.to_render.len()
    }

    /// A new frame asks for the render of watch `at` in `scope`; when that
    /// render waits already, the frame before it is never shown.
    pub(super) fn ask_frame(&mut self, at: WatchKey, scope: Scope) {
        self.frames.asked += 1;
        if self.render_at.contains_key(&(at, scope)) {
            self.frames.dropped += 1;
        }
        self.ask_render(at, scope);
    }

    /// The frames of animations since the start and the renders waiting at `now_ms`.
    pub fn frames(&self, now_ms: u64) -> Frames {
        let oldest = self.to_render.first_key_value().map(|(_, (_, _, asked_ms))| *asked_ms);
        Frames {
            waiting: self.to_render.len(),
            oldest_ms: oldest.map_or(0, |asked_ms| now_ms.saturating_sub(asked_ms)),
            ..self.frames
        }
    }
}
