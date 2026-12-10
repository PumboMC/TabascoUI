//! Tests of how content reaches its receivers.

use pumbo_common::id::Uuid;
use pumbo_text::NamedColor;

use super::*;
use crate::api::{Edition, GameMode, Player, Tag, Text};

fn t(s: &str) -> Text {
    Text::new(s).expect("a text")
}

fn roster(players: &[(&str, Edition)]) -> (Roster, Vec<PlayerId>) {
    let mut roster = Roster::default();
    let ids = players
        .iter()
        .enumerate()
        .map(|(i, (name, edition))| {
            roster.join(Player {
                uuid: Uuid(i as u128 + 1),
                name: name.to_string(),
                edition: *edition,
                world: "minecraft:overworld".into(),
                game_mode: GameMode::Survival,
            })
        })
        .collect();
    (roster, ids)
}

fn view(roster: &Roster, ids: &[PlayerId]) -> View {
    let mut view = View::new(Caps::pumpkin());
    for id in ids {
        view.joined(roster, *id);
    }
    view
}

/// Everything marked, sent in one go.
fn flush(view: &mut View, roster: &Roster) -> Vec<Op> {
    let mut out = Vec::new();
    for item in view.marked() {
        out.extend(view.diff(roster, &item));
    }
    out
}

fn nametag(prefix: &str) -> Object {
    Object::Nametag(Tag { prefix: t(prefix), suffix: t(""), color: NamedColor::White })
}

#[test]
fn target_content_reaches_every_viewer_once() {
    let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Java)]);
    let mut view = view(&roster, &ids);
    view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
    let ops = flush(&mut view, &roster);
    let mut viewers: Vec<PlayerId> = ops
        .iter()
        .filter_map(|op| match op {
            Op::TeamCreate { viewer, team, members, .. } if team == "tb_nalfa" && *members == ["Alfa"] => Some(*viewer),
            _ => None,
        })
        .collect();
    viewers.sort();
    assert_eq!(viewers, ids, "{ops:?}");
    assert_eq!(ops.len(), 3);
    // The same content again reaches nobody; a change reaches everyone once more.
    view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
    assert_eq!(flush(&mut view, &roster), []);
    view.tick(&roster, TEAM_MS);
    view.put(&roster, nametag("[B] "), Scope::Target(ids[0]));
    let ops = flush(&mut view, &roster);
    assert_eq!(ops.iter().filter(|op| matches!(op, Op::TeamUpdate { .. })).count(), 3, "{ops:?}");
}

#[test]
fn world_object_is_one_operation() {
    let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Bedrock)]);
    let mut view = view(&roster, &ids);
    view.put(&roster, Object::TabName(t("<red>Alfa")), Scope::Target(ids[0]));
    view.put(&roster, Object::TabOrder(10), Scope::Target(ids[0]));
    // One call reaches the whole world: one piece of work, not one per viewer.
    assert_eq!(view.marked(), [Item::TabName(ids[0]), Item::TabOrder(ids[0])]);
    let ops = flush(&mut view, &roster);
    assert_eq!(
        ops,
        [Op::TabName { target: ids[0], name: Some(t("<red>Alfa")) }, Op::TabOrder { target: ids[0], order: 10 }]
    );
}

#[test]
fn name_tag_teams_are_one_record_each() {
    let nicks: Vec<String> = (0..50).map(|i| format!("P{i}")).collect();
    let players: Vec<(&str, Edition)> = nicks.iter().map(|n| (n.as_str(), Edition::Java)).collect();
    let (mut roster, ids) = roster(&players);
    let mut view = view(&roster, &ids);
    for id in &ids {
        view.put(&roster, nametag("[A] "), Scope::Target(*id));
    }
    let ops = flush(&mut view, &roster);
    assert_eq!(ops.iter().filter(|op| matches!(op, Op::TeamCreate { .. })).count(), 50 * 50);
    // One record per team; a client holds a digest per team and nothing else.
    assert_eq!(view.records.len(), 50);
    assert!(view.clients.values().all(|c| c.teams.numbers().len() == 50));
    // A second later no change holds anything back, and none is kept.
    view.tick(&roster, TEAM_MS);
    assert!(view.changed.is_empty(), "{} kept", view.changed.len());
    // The first player leaves: his team goes from every client, then its record.
    roster.leave(Uuid(1));
    view.left(&roster, ids[0]);
    let ops = flush(&mut view, &roster);
    assert_eq!(ops.iter().filter(|op| matches!(op, Op::TeamDrop { team, .. } if team == "tb_np0")).count(), 49);
    assert_eq!(view.records.len(), 49);
    assert_eq!(view.records.number("tb_np0"), None);
}

#[test]
fn leave_clears_only_the_entries_of_its_player() {
    let (mut roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Java)]);
    let mut view = view(&roster, &ids);
    let header = Object::HeaderFooter { header: t("Head"), footer: t("") };
    for id in &ids {
        view.put(&roster, nametag("[A] "), Scope::Target(*id));
        view.put(&roster, Object::TabName(t("x")), Scope::Target(*id));
        view.put(&roster, header.clone(), Scope::Viewer(*id));
    }
    // Half of the work went: changes of teams are on record, the rest waits.
    view.serve(&roster, 50);
    let before: Vec<Item> = view.marks.keys().filter(|item| item.player() != ids[1]).cloned().collect();
    roster.leave(Uuid(2));
    view.left(&roster, ids[1]);
    let mine = |item: &Item| item.player() == ids[1];
    assert!(!view.marks.keys().any(mine) && !view.changed.keys().any(mine) && !view.later.keys().any(mine));
    assert!(!view.wanted.keys().any(|(_, scope)| matches!(scope, Scope::Viewer(p) | Scope::Target(p) if *p == ids[1])));
    // The others keep their marks, and get the drop of his team on top.
    assert!(before.iter().all(|item| view.marks.contains_key(item)), "{:?}", view.marks);
    assert_eq!(view.wanted.len(), 2 * 3);
}

const NETHER: &str = "minecraft:the_nether";

/// Moves the player of UUID `n` (1 for the first one) into `world`.
fn move_to(roster: &mut Roster, n: u128, world: &str) {
    if let Some(p) = roster.get_mut(Uuid(n)) {
        p.world = world.into();
    }
}

/// The players whose name went to the server at `now_ms`.
fn names_at(view: &mut View, roster: &Roster, now_ms: u64) -> Vec<PlayerId> {
    view.tick(roster, now_ms);
    let ops = flush(view, roster);
    ops.iter().filter_map(|op| if let Op::TabName { target, .. } = op { Some(*target) } else { None }).collect()
}

fn named(roster: &Roster, ids: &[PlayerId]) -> View {
    let mut view = view(roster, ids);
    for (id, p) in roster.iter() {
        view.put(roster, Object::TabName(t(&format!("<aqua>{}", p.name))), Scope::Target(id));
    }
    flush(&mut view, roster);
    view
}

#[test]
fn traveller_name_is_sent_at_once_and_again_after_1_s() {
    let (mut roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java)]);
    let mut view = named(&roster, &ids);
    move_to(&mut roster, 1, NETHER);
    view.travelled(&roster, ids[0], 0);
    assert_eq!(names_at(&mut view, &roster, 0), [ids[0]]);
    assert_eq!(names_at(&mut view, &roster, 999), []);
    assert_eq!(names_at(&mut view, &roster, 1_000), [ids[0]]);
    assert_eq!(names_at(&mut view, &roster, 5_000), []);
}

#[test]
fn world_names_are_resent_once_per_interval() {
    let players =
        [("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Java), ("Delta", Edition::Java)];
    let (mut roster, ids) = roster(&players);
    move_to(&mut roster, 1, NETHER);
    move_to(&mut roster, 2, NETHER);
    let mut view = named(&roster, &ids);
    let (alfa, beta, gamma, delta) = (ids[0], ids[1], ids[2], ids[3]);
    // Gamma and Delta arrive in the nether 300 ms apart.
    move_to(&mut roster, 3, NETHER);
    view.travelled(&roster, gamma, 0);
    assert_eq!(names_at(&mut view, &roster, 0), [gamma]);
    move_to(&mut roster, 4, NETHER);
    view.travelled(&roster, delta, 300);
    assert_eq!(names_at(&mut view, &roster, 300), [delta]);
    // One round for the whole world, in the class of name tags.
    view.tick(&roster, 1_000);
    let class = |id| view.marks.get(&Item::TabName(id)).map(|m| m.class);
    assert_eq!((class(alfa), class(beta)), (Some(TAGS), Some(TAGS)), "{:?}", view.marks);
    let mut round = names_at(&mut view, &roster, 1_000);
    round.sort();
    assert_eq!(round, [alfa, beta, gamma, delta]);
    assert_eq!(names_at(&mut view, &roster, 1_300), [delta]);
    // Gamma comes back at 1.5 s: the next round waits for 1 s after the last one.
    move_to(&mut roster, 3, "minecraft:overworld");
    view.travelled(&roster, gamma, 1_400);
    assert_eq!(names_at(&mut view, &roster, 1_400), [gamma]);
    move_to(&mut roster, 3, NETHER);
    view.travelled(&roster, gamma, 1_500);
    assert_eq!(names_at(&mut view, &roster, 1_500), [gamma]);
    assert_eq!(names_at(&mut view, &roster, 2_000), []);
    assert_eq!(names_at(&mut view, &roster, 2_400).len(), 1, "Gamma again, 1 s after its first travel");
    let mut round = names_at(&mut view, &roster, 2_500);
    round.sort();
    assert_eq!(round, [alfa, beta, gamma, delta]);
}

#[test]
fn nothing_is_spread_to_a_bedrock_viewer() {
    let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Gamma", Edition::Bedrock)]);
    let mut view = view(&roster, &ids);
    let header = Object::HeaderFooter { header: t("Head"), footer: t("Foot") };
    view.put(&roster, header, Scope::Global);
    view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
    view.put(&roster, Object::Scoreboard { title: t("Side"), lines: vec![t("one")] }, Scope::Viewer(ids[1]));
    let ops = flush(&mut view, &roster);
    let to_gamma: Vec<&Op> = ops.iter().filter(|op| format!("{op:?}").contains(&format!("{:?}", ids[1]))).collect();
    assert_eq!(to_gamma, Vec::<&Op>::new(), "{ops:?}");
    assert!(ops.contains(&Op::HeaderFooter { viewer: ids[0], header: t("Head"), footer: t("Foot") }));
}

/// A repair takes the teams of scoreboard lines off at once and never adopts
/// one as a name tag team: adopted, it was dropped after the new scoreboard
/// made it again, and every second repair left the lines empty.
#[test]
fn repair_never_drops_the_lines_it_opens_next() {
    let (roster, ids) = roster(&[("Alfa", Edition::Java)]);
    let mut view = view(&roster, &ids);
    let board = Object::Scoreboard { title: t("Top"), lines: vec![t("one"), t("two")] };
    view.put(&roster, board, Scope::Global);
    flush(&mut view, &roster);
    // The server has the two lines the mirror knows, one more, and a name tag team.
    let teams = ["tb_l0", "tb_l1", "tb_l7", "tb_ngone"].map(String::from);
    let now = view.desync(&roster, ids[0], &teams);
    let close = Op::ScoreboardClose { viewer: ids[0], objective: "tb_sb".into(), lines: 2 };
    assert_eq!(now, [close, Op::TeamDrop { viewer: ids[0], team: "tb_l7".into() }]);
    let later = flush(&mut view, &roster);
    let dropped: Vec<&str> = later
        .iter()
        .filter_map(|op| match op {
            Op::TeamDrop { team, .. } => Some(team.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, ["tb_ngone"], "{later:?}");
    assert!(later.contains(&Op::ScoreboardOpen { viewer: ids[0], objective: "tb_sb2".into(), title: t("Top") }));
    assert_eq!(later.iter().filter(|op| matches!(op, Op::ScoreboardLine { new: true, .. })).count(), 2, "{later:?}");
}
