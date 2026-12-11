//! `when`: a module picks the first of its variants whose condition holds,
//! top first. An empty `when` always holds.

use super::{Derived, Moment, Needs};
use crate::api::PLAY;
use crate::api::values::Placeholder;
use crate::template::Fill;
use crate::values;

impl Derived {
    /// The first of `when` that holds for one render, `Some(None)` when none
    /// does, `None` while a value it depends on is pending. A name without a
    /// condition never holds.
    pub fn first(
        &self,
        when: &[String],
        slots: &[(&str, &str)],
        keep: bool,
        at: Moment,
        value: &dyn Fn(&Placeholder) -> Fill,
    ) -> Option<Option<usize>> {
        for (index, name) in when.iter().enumerate() {
            let holds = if name.is_empty() { Some(Some(true)) } else { self.holds(name, slots, keep, at, value) };
            match holds {
                Some(Some(true)) => return Some(Some(index)),
                Some(None) => return None,
                Some(Some(false)) | None => {}
            }
        }
        Some(None)
    }

    /// What a choice among `when` needs: the sides of the expressions of its
    /// conditions and their permissions, without the texts they show.
    pub fn choice_needs(&self, when: &[String], needs: &mut Needs) {
        for condition in when.iter().filter_map(|name| self.conditions.get(name)) {
            condition.permissions().for_each(|node| needs.add(&values::permission(node), true));
            for side in condition.sides() {
                self.needs(side, false, PLAY, needs);
            }
        }
    }
}
