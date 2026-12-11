//! Gradients that move by themselves. `flow=<time>` moves a gradient along
//! its text by one pass in that time and on, `sweep=<time>` runs its first
//! color through the text once in that time, and `every=<time>` starts the
//! sweep again that long after the start of the last one, the text resting
//! in the last color in between. A step is a tenth of the time, at least
//! 50 ms. [`settle`] writes each moving gradient of a render as a gradient
//! that stands, so a step is a text like any other and the same step comes
//! back as the same text.

use super::gradient::{Gradient, Moves};
use super::rules::MAX_HOVER_DEPTH;
use super::{split_args, tag_at};

/// A step is at least this long.
const MIN_STEP_MS: u64 = 50;
/// The steps of one pass of `flow` and of one run of `sweep`.
const STEPS: u64 = 10;

/// "900ms", "0.9s", "2s" in milliseconds; at least one.
pub fn duration_ms(text: &str) -> Option<u64> {
    let text = text.trim();
    let (number, unit) = match text.strip_suffix("ms") {
        Some(number) => (number, 1.0),
        None => (text.strip_suffix('s')?, 1_000.0),
    };
    let ms = (number.parse::<f64>().ok()? * unit).round();
    // A float turns into an integer saturated, so a huge time is the longest one.
    (ms.is_finite() && ms >= 1.0).then_some(ms as u64)
}

/// A gradient that moves: how long one step shows, and which of its states
/// shows at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    step_ms: u64,
    /// One round: the steps, and the rest of a sweep.
    cycle_ms: u64,
    /// The states of a round; a sweep rests in the last one.
    states: u64,
}

impl Motion {
    fn of(moves: Moves) -> Motion {
        let step = |ms: u64| (ms / STEPS).max(MIN_STEP_MS);
        match moves {
            // Forth and back: the phase from 0 to 2 in twice the steps.
            Moves::Flow(ms) => {
                let step_ms = step(ms);
                Motion { step_ms, cycle_ms: step_ms.saturating_mul(2 * STEPS), states: 2 * STEPS }
            }
            Moves::Sweep { run_ms, every_ms } => {
                let step_ms = step(run_ms);
                Motion { step_ms, cycle_ms: every_ms.max(step_ms.saturating_mul(STEPS)), states: STEPS + 1 }
            }
        }
    }

    pub fn step_ms(&self) -> u64 {
        self.step_ms
    }

    /// The state at `now_ms`: the same state, the same text.
    pub fn state(&self, now_ms: u64) -> u64 {
        (now_ms % self.cycle_ms.max(1) / self.step_ms.max(1)).min(self.states - 1)
    }
}

/// The markup with every moving gradient written as it stands at `now_ms`,
/// as a gradient with a phase, and the gradients that move there. A gradient
/// whose step is shorter than `still_below_ms` stands: `flow` as written,
/// `sweep` in its last color.
pub fn settle(markup: &str, now_ms: u64, still_below_ms: u64) -> (String, Vec<Motion>) {
    let mut moving = Vec::new();
    if !markup.contains("flow=") && !markup.contains("sweep=") {
        return (markup.to_string(), moving);
    }
    let settled = each(markup, 0, &mut |gradient, moves, _| {
        let motion = Motion::of(moves);
        let stands = motion.step_ms < still_below_ms;
        if !stands {
            moving.push(motion);
        }
        let state = if stands { 0 } else { motion.state(now_ms) };
        let tag = |phase: f64| {
            let colors: Vec<String> = gradient.colors.iter().map(|c| format!("#{c:06x}")).collect();
            format!("<gradient:{}:{}>", colors.join(":"), number(phase))
        };
        let last = gradient.colors.last().copied().unwrap_or_default();
        match moves {
            Moves::Flow(_) => tag(gradient.phase + state as f64 / STEPS as f64),
            // The first color at the place `state / 9` of the text.
            Moves::Sweep { .. } if !stands && state < STEPS => {
                tag(gradient.phase + 2.0 - state as f64 / (STEPS - 1) as f64)
            }
            Moves::Sweep { .. } => format!("<gradient:#{last:06x}:#{last:06x}>"),
        }
    });
    (settled, moving)
}

/// The moving gradients of a text as written, each with its step, for the
/// warnings of a reload.
pub fn motions(markup: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    if markup.contains("flow=") || markup.contains("sweep=") {
        each(markup, 0, &mut |_, moves, written| {
            out.push((written.to_string(), Motion::of(moves).step_ms));
            written.to_string()
        });
    }
    out
}

/// A phase as a short number: the same phase, the same text.
fn number(phase: f64) -> String {
    let written = format!("{phase:.4}");
    written.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `markup` with each moving gradient tag, hover texts too, replaced by what
/// `tag` makes of the gradient, its motion and the tag as written.
fn each(markup: &str, depth: usize, tag: &mut dyn FnMut(&Gradient, Moves, &str) -> String) -> String {
    let chars: Vec<char> = markup.chars().collect();
    let mut out = String::with_capacity(markup.len());
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '\\' {
            out.push(c);
            if let Some(&next @ ('<' | '\\')) = chars.get(i + 1) {
                out.push(next);
                i += 1;
            }
            i += 1;
            continue;
        }
        let Some((end, body)) = (c == '<').then(|| tag_at(&chars, i)).flatten() else {
            out.push(c);
            i += 1;
            continue;
        };
        let written: String = chars.get(i..=end).unwrap_or_default().iter().collect();
        i = end + 1;
        match Gradient::parse(&body) {
            Some(gradient) if let Some(moves) = gradient.moves => out.push_str(&tag(&gradient, moves, &written)),
            _ => out.push_str(&hover(&body, depth, tag).unwrap_or(written)),
        }
    }
    out
}

/// A hover tag whose text has a moving gradient, written again with what
/// `tag` makes of it.
fn hover(body: &str, depth: usize, tag: &mut dyn FnMut(&Gradient, Moves, &str) -> String) -> Option<String> {
    let args = split_args(body);
    let named = |n: usize, name: &str| args.get(n).is_some_and(|a| a.eq_ignore_ascii_case(name));
    if !named(0, "hover") || !named(1, "show_text") || depth >= MAX_HOVER_DEPTH {
        return None;
    }
    let text = args.get(2..).unwrap_or_default().join(":");
    let inner = each(&text, depth + 1, tag);
    (inner != text).then(|| format!("<hover:show_text:'{}'>", inner.replace('\\', "\\\\").replace('\'', "\\'")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{PLAY, STILL, Text};

    /// The color of each character of `markup` settled at `now_ms`, where a
    /// gradient with a step under `still_below_ms` stands still.
    fn shown(markup: &str, now_ms: u64, still_below_ms: u64) -> Vec<Option<u32>> {
        let (settled, _) = settle(markup, now_ms, still_below_ms);
        let text = Text::new(&settled).expect("a text");
        crate::text::gradient::tests::colors(&text).into_iter().map(|(_, rgb, _)| rgb).collect()
    }

    #[test]
    fn durations_read_like_the_table() {
        for (written, ms) in [("900ms", 900), ("0.9s", 900), ("2s", 2_000), (" 1.5s ", 1_500)] {
            assert_eq!(duration_ms(written), Some(ms), "{written}");
        }
        for written in ["2", "s", "-1s", "1.5m", "0s", "ms", "infs", "nans"] {
            assert_eq!(duration_ms(written), None, "{written}");
        }
    }

    const FLOW: &str = "<gradient:#ff0000:#0000ff:flow=2s>abc";

    #[test]
    fn flow_moves_a_step_at_a_time() {
        let written = [Some(0xFF0000), Some(0x800080), Some(0x0000FF)];
        assert_eq!(shown(FLOW, 0, PLAY), written);
        assert_eq!(shown(FLOW, 199, PLAY), written);
        assert_eq!(shown(FLOW, 2_000, PLAY), [Some(0x0000FF), Some(0x800080), Some(0xFF0000)]);
        assert_eq!(shown(FLOW, 4_000, PLAY), written);
        // A step is a tenth of the time, at least 50 ms; the state changes with each one.
        let steps = |markup: &str| settle(markup, 0, PLAY).1.iter().map(Motion::step_ms).collect::<Vec<_>>();
        assert_eq!((steps(FLOW), steps("<gradient:red:blue:flow=0.3s>ab")), (vec![200], vec![50]));
        let motion = settle(FLOW, 0, PLAY).1[0];
        assert_eq!([0, 199, 200, 3_999, 4_000].map(|now_ms| motion.state(now_ms)), [0, 0, 1, 19, 0]);
        // A phase before the motion moves the gradient as without one.
        let phase = "<gradient:#ff0000:#0000ff:0.5:flow=2s>abc";
        assert_eq!(shown(phase, 0, PLAY), shown("<gradient:#ff0000:#0000ff:0.5>abc", 0, PLAY));
        // The warnings of a reload name the tag and its step.
        assert_eq!(
            motions(&format!("{FLOW} <gradient:red:blue>x")),
            [("<gradient:#ff0000:#0000ff:flow=2s>".into(), 200)]
        );
    }

    const SWEEP: &str = "<gradient:#FFF1D6:#F28C28:#F28C28:sweep=0.9s:every=2.7s>Pumbo";

    #[test]
    fn sweep_runs_once_and_rests() {
        assert_eq!(shown(SWEEP, 0, PLAY).first(), Some(&Some(0xFFF1D6)));
        assert_eq!(shown(SWEEP, 810, PLAY).last(), Some(&Some(0xFFF1D6)));
        for now_ms in [900, 2_699] {
            assert_eq!(shown(SWEEP, now_ms, PLAY), [Some(0xF28C28); 5], "{now_ms}");
        }
        assert_eq!(shown(SWEEP, 2_700, PLAY), shown(SWEEP, 0, PLAY));
        let motion = settle(SWEEP, 0, PLAY).1[0];
        assert_eq!([0, 810, 900, 2_699, 2_700].map(|now_ms| motion.state(now_ms)), [0, 9, 10, 10, 0]);
        // Without `every` it starts again at once.
        let again = "<gradient:#FFF1D6:#F28C28:#F28C28:sweep=0.9s>Pumbo";
        assert_eq!(shown(again, 900, PLAY), shown(again, 0, PLAY));
        assert_ne!(shown(again, 810, PLAY), shown(again, 0, PLAY));
    }

    #[test]
    fn moving_gradient_stands_still_where_asked() {
        assert_eq!(shown(FLOW, 2_000, STILL), [Some(0xFF0000), Some(0x800080), Some(0x0000FF)], "as written");
        assert_eq!(shown(SWEEP, 0, STILL), [Some(0xF28C28); 5], "in the last color");
        assert_eq!((settle(FLOW, 2_000, STILL).1, settle(SWEEP, 0, STILL).1), (Vec::new(), Vec::new()));
        // A step of a second plays where steps under a second stand.
        assert_eq!(settle("<gradient:red:blue:flow=10s>ab", 0, 1_000).1.len(), 1);
        assert_eq!(settle("<gradient:red:blue:flow=2s>ab", 0, 1_000).1.len(), 0);
    }

    #[test]
    fn gradient_with_an_unknown_word_stays_as_written() {
        for bad in [
            "<gradient:red:blue:flow=2s:sweep=1s>ab",
            "<gradient:red:blue:every=2s>ab",
            "<gradient:red:blue:flow=2s:every=2s>ab",
            "<gradient:red:blue:fast>ab",
            "<gradient:red:blue:flow=2>ab",
            "<gradient:red:blue:flow=2s:0.5>ab",
        ] {
            let (settled, moving) = settle(bad, 0, PLAY);
            assert_eq!((Text::new(&settled).expect("a text").plain(), moving.len()), (bad.to_string(), 0), "{bad}");
        }
        // A gradient without motion stays as it is; one in a hover moves too.
        assert_eq!(settle("<gradient:red:blue>ab", 0, PLAY), ("<gradient:red:blue>ab".to_string(), Vec::new()));
        assert_eq!(settle("<hover:show_text:'<gradient:red:blue:flow=2s>ab'>x", 0, PLAY).1.len(), 1);
    }
}
