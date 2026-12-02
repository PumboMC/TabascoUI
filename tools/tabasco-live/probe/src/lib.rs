//! tabtest: the measurement plugin of the PumboTabasco live tests T1-T10.
//! One console command, `tt <op> ...`; every op logs one `TT` line with its time.
#![allow(clippy::all)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

use pumpkin_plugin_api::boss_bar::{BossBar, BossBarColor, BossBarDivision};
use pumpkin_plugin_api::command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::common::{GameMode, NamedColor};
use pumpkin_plugin_api::events::{
    EventData, EventHandler, EventPriority, PlayerChangeWorldEvent, PlayerChangedWorldEvent, PlayerChatEvent,
    PlayerGamemodeChangeEvent, PlayerJoinEvent, PlayerLeaveEvent, PlayerResourcePackStatusEvent, PlayerRespawnEvent,
    ServerLoadEvent,
};
use pumpkin_plugin_api::java_packets::{CRemovePlayerInfo, CWorldEvent, ClientboundPacket as JavaPacket};
use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::permission::{Permission, PermissionDefault};
use pumpkin_plugin_api::player::{ChatMode, JavaResourcePack};
use pumpkin_plugin_api::scheduler::{schedule_delayed_task, schedule_repeating_task};
use pumpkin_plugin_api::scoreboard::{CollisionRule, DisplaySlot, NametagVisibility, NumberFormat, RenderType, Scoreboard, TeamSettings};
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::uuid::Uuid;
use pumpkin_plugin_api::wit::pumpkin::plugin::sounds::{Sound, SoundCategory};
use pumpkin_plugin_api::{Context, Player, Plugin, PluginMetadata, Server, ipc, register_plugin};
use serde_json::{Value, json};

const PIE: &str = "PumpkinPIE";
const PACK_ID: Uuid = Uuid { high: 0x7461_6261_7363_6f00, low: 0x0000_0000_0000_0001 };

/// 0 pass, 1 cancel only, 2 cancel + system line (builder), 3 cancel + system line (to-json -> from-json).
static CHAT: AtomicU8 = AtomicU8::new(0);
static SB_ON_JOIN: AtomicBool = AtomicBool::new(false);
static RESEND: AtomicBool = AtomicBool::new(false);
static ON_REQUEST: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static BARS: RefCell<BTreeMap<String, BossBar>> = const { RefCell::new(BTreeMap::new()) };
}

fn out(s: &str) {
    log(LogLevel::Info, &format!("TT {s}"));
}

fn txt(s: &str) -> TextComponent {
    TextComponent::from_legacy_string_with_code(s, '&')
}

fn glyph(label: &str) -> TextComponent {
    TextComponent::text(label).add_child(TextComponent::text("\u{E000}").font("tabasco:icons").color_named(NamedColor::White))
}

fn id(u: &Uuid) -> String {
    format!("{:016x}{:016x}", u.high, u.low)
}

fn settings(prefix: TextComponent, suffix: TextComponent) -> TeamSettings {
    TeamSettings {
        display_name: TextComponent::text("tb"),
        friendly_fire: true,
        see_friendly_invisibles: false,
        nametag_visibility: NametagVisibility::Always,
        collision_rule: CollisionRule::Always,
        color: NamedColor::White,
        prefix,
        suffix,
    }
}

fn entry(i: usize) -> String {
    format!("§{:x}", i % 16)
}

fn sidebar(sb: &Scoreboard, n: usize) {
    sb.add_objective("tb_sb", txt("&6Tabasco"), RenderType::Integer, Some(NumberFormat::Blank));
    sb.set_display_slot(DisplaySlot::Sidebar, "tb_sb");
    for i in 0..n {
        let team = format!("tb_l{i}");
        sb.create_team(&team, settings(txt(&format!("&fline {i}")), txt("")));
        sb.add_player_to_team(&team, &entry(i));
        sb.update_score(&entry(i), "tb_sb", (n - i) as i32, None);
    }
}

fn time<F: FnMut()>(name: &str, n: u32, mut f: F) -> String {
    let t = Instant::now();
    for _ in 0..n {
        f();
    }
    let us = t.elapsed().as_micros();
    format!("{name}={:.1}us ", us as f64 / f64::from(n.max(1)))
}

fn pie(request: &Value) -> Result<Value, String> {
    let bytes = serde_json::to_vec(request).map_err(|e| e.to_string())?;
    match ipc::send_ipc_message(PIE, &bytes) {
        Err(()) => Err("no PumpkinPIE (outer error)".into()),
        Ok(Err(e)) => Err(format!("PumpkinPIE handler error: {e}")),
        Ok(Ok(reply)) => serde_json::from_slice(&reply).map_err(|e| e.to_string()),
    }
}

fn resend_names(server: &Server) {
    for p in server.get_all_players() {
        let name = p.get_name();
        p.set_tab_list_name(Some(txt(&format!("&a[T] &f{name}"))));
    }
}

fn run(server: &Server, line: &str) -> String {
    let (op, rest) = line.split_once(' ').unwrap_or((line, ""));
    let a: Vec<&str> = rest.splitn(4, ' ').collect();
    let arg = |i: usize| a.get(i).copied().unwrap_or("");
    // Everything after the first `n` words.
    let tail = |n: usize| rest.splitn(n + 1, ' ').nth(n).unwrap_or("").to_string();
    let who = |name: &str| server.get_player_by_name(name).ok_or_else(|| format!("no player {name}"));
    let res: Result<String, String> = (|| {
        Ok(match op {
            "info" => {
                let mut s = format!("pumpkin-version={} ", server.get_sys_info().pumpkin_version);
                for (i, w) in server.get_all_worlds().iter().enumerate() {
                    s += &format!("world[{i}]={}/{} ", w.get_name(), w.get_dimension());
                }
                for p in server.get_all_players() {
                    let java = p.as_java();
                    let (cm, loc) = java
                        .as_ref()
                        .map(|j| {
                            let st = j.get_settings();
                            (format!("{:?}", st.chat_mode), st.locale)
                        })
                        .unwrap_or_default();
                    s += &format!(
                        "| {} {} world={} gm={:?} ping={} java={} chat={cm} locale={loc} ",
                        p.get_name(),
                        id(&p.get_id()),
                        p.get_world().get_dimension(),
                        p.get_gamemode(),
                        p.get_ping(),
                        java.is_some()
                    );
                }
                s
            }
            "hf" => {
                let t = tail(1);
                let (h, f) = t.split_once('|').unwrap_or((&t, ""));
                who(arg(0))?.set_tab_list_header_footer(txt(h), txt(f));
                "ok".into()
            }
            "name" => {
                let t = tail(1);
                who(arg(0))?.set_tab_list_name(if t == "-" { None } else { Some(txt(&t)) });
                "ok".into()
            }
            "order" => {
                who(arg(0))?.set_tab_list_order(arg(1).parse().map_err(|_| "number")?);
                "ok".into()
            }
            "lat" => {
                who(arg(0))?.set_tab_list_latency(arg(1).parse().map_err(|_| "number")?);
                "ok".into()
            }
            "listed" => {
                who(arg(0))?.set_tab_list_listed(arg(1) == "1");
                "ok".into()
            }
            "gm" => {
                let mode = if arg(1) == "spectator" { GameMode::Spectator } else { GameMode::Survival };
                format!("{}", who(arg(0))?.set_gamemode(mode))
            }
            "tpw" => {
                let w = server.get_all_worlds().into_iter().nth(arg(1).parse().unwrap_or(0)).ok_or("no world")?;
                who(arg(0))?.teleport_world(w, (0.5, 120.0, 0.5), None, None);
                "ok".into()
            }
            "kill" => {
                who(arg(0))?.kill();
                "ok".into()
            }
            "ab" => {
                who(arg(0))?.show_actionbar(txt(&tail(1)));
                "ok".into()
            }
            "sys" => {
                who(arg(0))?.send_system_message(txt(&tail(2)), arg(1) == "1");
                "ok".into()
            }
            "sound" => {
                who(arg(0))?.play_sound(Sound::BlockNoteBlockPling, SoundCategory::Master, 1.0, 1.0);
                "ok".into()
            }
            "perm" => format!("{}", who(arg(0))?.has_permission(arg(1))),
            // ipc <plugin> <json>: a message of another plugin, and the answer.
            "ipc" => match ipc::send_ipc_message(arg(0), tail(1).as_bytes()) {
                Err(()) => format!("no plugin {}", arg(0)),
                Ok(Err(e)) => format!("handler error: {e}"),
                Ok(Ok(r)) => String::from_utf8_lossy(&r).into_owned(),
            },
            // perms <hello|fill player text|info player|bench n>: the native messages of PumboPerms.
            "perms" => {
                let ask = |v: &Value| -> String {
                    let bytes = serde_json::to_vec(v).unwrap_or_default();
                    match ipc::send_ipc_message("pumboperms", &bytes) {
                        Err(()) => "no pumboperms (outer error)".into(),
                        Ok(Err(e)) => format!("handler error: {e}"),
                        Ok(Ok(r)) => String::from_utf8_lossy(&r).into_owned(),
                    }
                };
                let dashed = |u: &Uuid| {
                    let h = id(u);
                    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
                };
                match arg(0) {
                    "hello" => ask(&json!({"op": "hello"})),
                    "info" => {
                        let p = who(arg(1))?;
                        ask(&json!({"op": "info", "uuid": dashed(&p.get_id()), "world": p.get_world().get_name()}))
                    }
                    "fill" => {
                        let p = who(arg(1))?;
                        let text = tail(2).replace("|", "\u{1}");
                        ask(&json!({"op": "fill", "uuid": dashed(&p.get_id()), "world": p.get_world().get_name(), "text": text}))
                            .replace('\u{1}', "|")
                    }
                    "bench" => {
                        let n: u32 = arg(1).parse().unwrap_or(200);
                        let players = server.get_all_players();
                        let ids: Vec<(String, String)> = players.iter().map(|p| (dashed(&p.get_id()), p.get_world().get_name())).collect();
                        let joined = "%pumboperms_prefix%\u{1}%pumboperms_suffix%\u{1}%pumboperms_weight%\u{1}%pumboperms_rank%\u{1}%pumboperms_meta:color%";
                        let mut out = format!("players={} ", ids.len());
                        let mut i = 0usize;
                        out += &time("fill5", n, || {
                            let (u, w) = &ids[i % ids.len()];
                            i += 1;
                            drop(ask(&json!({"op": "fill", "uuid": u, "world": w, "text": joined})));
                        });
                        out += &time("info", n, || {
                            let (u, w) = &ids[i % ids.len()];
                            i += 1;
                            drop(ask(&json!({"op": "info", "uuid": u, "world": w})));
                        });
                        out += &time("hello", n, || drop(ask(&json!({"op": "hello"}))));
                        out
                    }
                    other => return Err(format!("perms: unknown {other}")),
                }
            }
            // tick <n> <busy_ms>: a task every tick; logs the gaps between its runs. The third run spins for busy_ms.
            "tick" => {
                let n: usize = arg(0).parse().unwrap_or(100);
                let busy: u128 = arg(1).parse().unwrap_or(0);
                let start = Instant::now();
                let samples = std::sync::Mutex::new(Vec::<u128>::new());
                let task = std::sync::Arc::new(AtomicU64::new(u64::MAX));
                let mine = task.clone();
                let id = schedule_repeating_task(1, 1, move |_s| {
                    let Ok(mut v) = samples.lock() else { return };
                    if v.len() >= n {
                        return;
                    }
                    v.push(start.elapsed().as_micros());
                    if busy > 0 && v.len() == 3 {
                        let spin = Instant::now();
                        while spin.elapsed().as_millis() < busy {}
                    }
                    if v.len() == n {
                        pumpkin_plugin_api::wit::pumpkin::plugin::scheduler::cancel_task(mine.load(Ordering::Relaxed) as u32);
                        let gaps: Vec<u128> = v.windows(2).map(|w| w[1] - w[0]).collect();
                        let (min, max) = (gaps.iter().min().copied().unwrap_or(0), gaps.iter().max().copied().unwrap_or(0));
                        let avg = gaps.iter().sum::<u128>() / gaps.len().max(1) as u128;
                        out(&format!("tick done runs={n} busy_ms={busy} gap_us min={min} avg={avg} max={max} first={:?}", gaps.iter().take(12).collect::<Vec<_>>()));
                    }
                });
                task.store(u64::from(id), Ordering::Relaxed);
                format!("task {id}")
            }
            // Removes a tab entry at one viewer through send-packet.
            "pir" => {
                let hex = arg(1);
                let high = u64::from_str_radix(hex.get(..16).ok_or("uuid")?, 16).map_err(|_| "uuid")?;
                let low = u64::from_str_radix(hex.get(16..32).ok_or("uuid")?, 16).map_err(|_| "uuid")?;
                let jp = who(arg(0))?.as_java().ok_or("not java")?;
                jp.send_packet(&JavaPacket::CRemovePlayerInfo(CRemovePlayerInfo { players: vec![Uuid { high, low }] }));
                "ok".into()
            }
            // A level event (sound without the sound enum) for one player, at his position.
            "lev" => {
                let p = who(arg(0))?;
                let (x, y, z) = p.get_position();
                let jp = p.as_java().ok_or("not java")?;
                jp.send_packet(&JavaPacket::CWorldEvent(CWorldEvent {
                    event: arg(1).parse().map_err(|_| "number")?,
                    location: (x as i32, y as i32, z as i32),
                    data: 0,
                    disable_relative_volume: false,
                }));
                "ok".into()
            }
            // A named sound for the whole world of the player, at his position.
            "wsound" => {
                let p = who(arg(0))?;
                p.get_world().play_custom_sound(arg(1), SoundCategory::Master, p.get_position(), 1.0, 1.0);
                "ok".into()
            }
            "chat" => {
                CHAT.store(arg(0).parse().unwrap_or(0), Ordering::Relaxed);
                "ok".into()
            }
            "sbjoin" => {
                SB_ON_JOIN.store(arg(0) == "1", Ordering::Relaxed);
                "ok".into()
            }
            "resend" => {
                RESEND.store(arg(0) == "1", Ordering::Relaxed);
                "ok".into()
            }
            // sb <player> <make n|upd i text|updbug i text|title text|dup|fixed i|rm n|reset>
            "sb" => {
                let jp = who(arg(0))?.as_java().ok_or("not java")?;
                let sb = jp.get_scoreboard();
                let i: usize = arg(2).parse().unwrap_or(0);
                match arg(1) {
                    "make" => sidebar(&sb, if i == 0 { 3 } else { i }),
                    "upd" => {
                        sb.update_team(&format!("tb_l{i}"), settings(txt(&tail(3)), txt("")));
                        sb.add_player_to_team(&format!("tb_l{i}"), &entry(i));
                    }
                    "updbug" => {
                        let before = sb.get_team_players(&format!("tb_l{i}"));
                        sb.update_team(&format!("tb_l{i}"), settings(txt(&tail(3)), txt("")));
                        let after = sb.get_team_players(&format!("tb_l{i}"));
                        return Ok(format!("members before={before:?} after={after:?}"));
                    }
                    "title" => sb.update_objective("tb_sb", txt(&tail(2)), RenderType::Integer, Some(NumberFormat::Blank)),
                    "dup" => sb.add_objective("tb_sb", txt("&6Tabasco"), RenderType::Integer, Some(NumberFormat::Blank)),
                    "fixed" => sb.update_score(&entry(i), "tb_sb", 1, Some(NumberFormat::Fixed(txt("&7fixed")))),
                    "rm" => {
                        sb.remove_objective("tb_sb");
                        for l in 0..i {
                            sb.remove_team(&format!("tb_l{l}"));
                        }
                    }
                    "reset" => jp.reset_scoreboard(),
                    other => return Err(format!("sb: unknown {other}")),
                }
                "ok".into()
            }
            // team <w|p> <player> <make|add|upd|members|rmm|rm|teams> then "<team> [arg]" as the tail
            "team" => {
                let p = who(arg(1))?;
                let sb = if arg(0) == "w" { p.get_world().get_scoreboard() } else { p.as_java().ok_or("not java")?.get_scoreboard() };
                let t = tail(3);
                let (team, val) = t.split_once(' ').unwrap_or((&t, ""));
                match arg(2) {
                    "make" => sb.create_team(team, settings(txt(val), txt(""))),
                    "add" => sb.add_player_to_team(team, val),
                    "upd" => sb.update_team(team, settings(txt(val), txt(""))),
                    "members" => return Ok(format!("{:?}", sb.get_team_players(team))),
                    "teams" => return Ok(format!("{:?}", sb.get_teams())),
                    "rmm" => sb.remove_player_from_team(team, val),
                    "rm" => sb.remove_team(team),
                    other => return Err(format!("team: unknown {other}")),
                }
                "ok".into()
            }
            // bar <new|add|rem|title|health|color|removeall|drop|players> <id> [value]
            "bar" => {
                let (sub, key, val) = (arg(0), arg(1).to_string(), tail(2));
                if sub == "new" {
                    let bar = BossBar::new(txt(&val), BossBarColor::Red, BossBarDivision::NoDivision);
                    BARS.with(|b| b.borrow_mut().insert(key, bar));
                    return Ok("ok".into());
                }
                if sub == "drop" {
                    let bar = BARS.with(|b| b.borrow_mut().remove(&key));
                    return Ok(format!("dropped={}", bar.is_some()));
                }
                // The bar leaves the map for the host call and comes back after it.
                let bar = BARS.with(|b| b.borrow_mut().remove(&key)).ok_or("no bar")?;
                let r = match sub {
                    "add" => who(&val).map(|p| bar.add_player(p)).map(|()| "ok".to_string()),
                    "rem" => who(&val).map(|p| bar.remove_player(p)).map(|()| "ok".to_string()),
                    "title" => Ok({
                        bar.set_title(txt(&val));
                        "ok".into()
                    }),
                    "health" => Ok({
                        bar.set_health(val.parse().unwrap_or(0.5));
                        "ok".into()
                    }),
                    "color" => Ok({
                        bar.set_color(if val == "blue" { BossBarColor::Blue } else { BossBarColor::Green });
                        "ok".into()
                    }),
                    "removeall" => Ok({
                        bar.remove_all();
                        "ok".into()
                    }),
                    "players" => Ok(format!("{:?}", bar.get_players().iter().map(Player::get_name).collect::<Vec<_>>())),
                    other => Err(format!("bar: unknown {other}")),
                };
                BARS.with(|b| b.borrow_mut().insert(key, bar));
                r?
            }
            "glyph" => {
                let p = who(arg(0))?;
                let name = p.get_name();
                p.set_tab_list_name(Some(glyph("name ")));
                p.set_tab_list_header_footer(glyph("header "), glyph("footer "));
                p.show_actionbar(glyph("actionbar "));
                p.send_system_message(glyph("chat "), false);
                let sb = p.as_java().ok_or("not java")?.get_scoreboard();
                sb.create_team("tb_glyph", settings(glyph("prefix "), txt("")));
                sb.add_player_to_team("tb_glyph", &name);
                let bar = BossBar::new(glyph("bar "), BossBarColor::Red, BossBarDivision::NoDivision);
                bar.add_player(p);
                BARS.with(|b| b.borrow_mut().insert("glyph".into(), bar));
                "ok".into()
            }
            "pack" => {
                let jp = who(arg(0))?.as_java().ok_or("not java")?;
                jp.send_resource_pack(JavaResourcePack {
                    id: PACK_ID,
                    url: arg(1).into(),
                    hash: arg(2).into(),
                    forced: arg(3) == "1",
                    prompt_message: Some(txt("&6Tabasco icons")),
                });
                "ok".into()
            }
            "packrm" => {
                who(arg(0))?.as_java().ok_or("not java")?.remove_resource_pack(PACK_ID);
                "ok".into()
            }
            "json" => {
                let p = who(arg(0))?;
                let line = TextComponent::text("")
                    .add_child(
                        TextComponent::text("[Admin] ")
                            .color_named(NamedColor::Red)
                            .hover_show_text(TextComponent::text("Rank: Admin"))
                            .click_suggest_command("/msg x "),
                    )
                    .add_child(TextComponent::text("x").font("tabasco:icons").shadow_color(pumpkin_plugin_api::common::ArgbColor { a: 255, r: 1, g: 2, b: 3 }));
                let j = line.to_json();
                let back = TextComponent::from_json(&j);
                let ok = back.is_ok();
                if let Ok(c) = back {
                    p.send_system_message(c, false);
                }
                let custom = tail(1);
                let custom_ok = if custom.is_empty() {
                    "-".to_string()
                } else {
                    match TextComponent::from_json(&custom) {
                        Ok(c) => {
                            p.send_system_message(c, false);
                            "sent".into()
                        }
                        Err(e) => format!("error: {e}"),
                    }
                };
                format!("to_json={j} from_json_ok={ok} custom={custom_ok}")
            }
            "bench" => {
                let n: u32 = arg(0).parse().unwrap_or(1000);
                let p = server.get_all_players().into_iter().next().ok_or("no players")?;
                let name = p.get_name();
                let jp = p.as_java().ok_or("not java")?;
                let psb = jp.get_scoreboard();
                let wsb = p.get_world().get_scoreboard();
                psb.create_team("tb_bench", settings(txt("a"), txt("")));
                wsb.create_team("tb_wbench", settings(txt("a"), txt("")));
                psb.add_objective("tb_bobj", txt("b"), RenderType::Integer, Some(NumberFormat::Blank));
                let mut s = format!("n={n} players={} ", server.get_player_count());
                s += &time("text", n, || drop(TextComponent::text("x")));
                s += &time("legacy", n, || drop(txt("&cRed &lbold &#ff8800hex")));
                s += &time("from_json", n, || {
                    drop(TextComponent::from_json(r#"{"text":"a","color":"red","extra":[{"text":"b","bold":true}]}"#));
                });
                s += &time("builder5", n, || {
                    drop(TextComponent::text("a").color_named(NamedColor::Red).bold(true).add_child(TextComponent::text("b")).italic(true));
                });
                s += &time("get_ping", n, || drop(p.get_ping()));
                s += &time("get_name", n, || drop(p.get_name()));
                s += &time("get_world_name", n, || drop(p.get_world().get_name()));
                s += &time("get_all_players", n, || drop(server.get_all_players()));
                s += &time("get_player_by_name", n, || drop(server.get_player_by_name(&name)));
                s += &time("has_permission", n, || drop(p.has_permission("tabtest:x")));
                s += &time("get_settings", n, || drop(jp.get_settings()));
                s += &time("set_latency", n, || p.set_tab_list_latency(42));
                s += &time("set_order", n, || p.set_tab_list_order(7));
                s += &time("set_name", n, || p.set_tab_list_name(Some(TextComponent::text("bench"))));
                s += &time("header_footer", n, || p.set_tab_list_header_footer(TextComponent::text("h"), TextComponent::text("f")));
                s += &time("actionbar", n, || p.show_actionbar(TextComponent::text("a")));
                s += &time("p_update_team+add", n, || {
                    psb.update_team("tb_bench", settings(TextComponent::text("p"), TextComponent::text("")));
                    psb.add_player_to_team("tb_bench", "§0");
                });
                s += &time("w_update_team+add", n, || {
                    wsb.update_team("tb_wbench", settings(TextComponent::text("p"), TextComponent::text("")));
                    wsb.add_player_to_team("tb_wbench", "§0");
                });
                s += &time("p_update_score", n, || psb.update_score("§0", "tb_bobj", 1, None));
                s += &time("pie_ping", n.min(200), || drop(pie(&json!({"op": "ping"}))));
                p.set_tab_list_name(None);
                psb.remove_team("tb_bench");
                wsb.remove_team("tb_wbench");
                psb.remove_objective("tb_bobj");
                s
            }
            // pie <ping|reg|single text|batch lines v|n text>
            "pie" => match arg(0) {
                "ping" => format!("{:?}", pie(&json!({"op": "ping"}))),
                "reg" => format!(
                    "{:?}",
                    pie(&json!({"op": "register_expansion", "namespace": "tabtest", "placeholders": ["x"], "cache": {"kind": "never"}}))
                ),
                "single" => format!("{:?}", pie(&json!({"op": "set_placeholders", "text": tail(2), "viewer": arg(1)}))),
                "batch" => {
                    let lines: usize = arg(1).parse().unwrap_or(100);
                    let text = tail(3);
                    let names: Vec<String> = server.get_all_players().iter().map(Player::get_name).collect();
                    let build = Instant::now();
                    let requests: Vec<Value> = (0..lines)
                        .map(|i| match (arg(2), names.get(i % names.len().max(1))) {
                            ("v", Some(n)) => json!({"viewer": n, "text": text}),
                            _ => json!({"text": text}),
                        })
                        .collect();
                    let req = json!({"op": "set_placeholders_batch", "requests": requests});
                    let bytes = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
                    let built = build.elapsed().as_micros();
                    let before = ON_REQUEST.load(Ordering::Relaxed);
                    let t = Instant::now();
                    let reply = ipc::send_ipc_message(PIE, &bytes);
                    let call = t.elapsed().as_micros();
                    let parse = Instant::now();
                    let v: Value = match reply {
                        Ok(Ok(r)) => serde_json::from_slice(&r).map_err(|e| e.to_string())?,
                        other => return Err(format!("ipc: {other:?}")),
                    };
                    let parsed = parse.elapsed().as_micros();
                    let results = v.pointer("/resolved_batch/results").and_then(Value::as_array).cloned().unwrap_or_default();
                    let unresolved = results.iter().filter(|r| r.get("unresolved").and_then(Value::as_array).is_some_and(|u| !u.is_empty())).count();
                    format!(
                        "lines={lines} request_bytes={} build={built}us ipc={call}us parse={parsed}us ok={} results={} with_unresolved={unresolved} on_request_calls={} first={}",
                        bytes.len(),
                        v.get("ok").and_then(Value::as_bool).unwrap_or(false),
                        results.len(),
                        ON_REQUEST.load(Ordering::Relaxed) - before,
                        results.first().map(Value::to_string).unwrap_or_else(|| v.to_string())
                    )
                }
                other => return Err(format!("pie: unknown {other}")),
            },
            other => return Err(format!("unknown op {other}")),
        })
    })();
    res.unwrap_or_else(|e| format!("ERROR {e}"))
}

struct Tt;
impl CommandHandler for Tt {
    fn handle(&self, _sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        let line = match args.get_value("args") {
            Arg::Simple(s) | Arg::Msg(s) => s,
            _ => String::new(),
        };
        let t = Instant::now();
        let r = run(&server, &line);
        out(&format!("[{line}] -> {r} ({} us)", t.elapsed().as_micros()));
        Ok(1)
    }
}

struct Ev;
impl EventHandler<PlayerJoinEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<PlayerJoinEvent>) -> EventData<PlayerJoinEvent> {
        out(&format!("event join {}", e.player.get_name()));
        if SB_ON_JOIN.load(Ordering::Relaxed) {
            if let Some(jp) = e.player.as_java() {
                sidebar(&jp.get_scoreboard(), 3);
                out("event join: sidebar made in the join handler");
            }
        }
        e
    }
}
impl EventHandler<PlayerLeaveEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<PlayerLeaveEvent>) -> EventData<PlayerLeaveEvent> {
        out(&format!("event leave {}", e.player.get_name()));
        e
    }
}
impl EventHandler<PlayerChangeWorldEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<PlayerChangeWorldEvent>) -> EventData<PlayerChangeWorldEvent> {
        out(&format!("event change-world(before) {} {} -> {}", e.player.get_name(), e.previous_world.get_dimension(), e.new_world.get_dimension()));
        e
    }
}
impl EventHandler<PlayerChangedWorldEvent> for Ev {
    fn handle(&self, s: Server, e: EventData<PlayerChangedWorldEvent>) -> EventData<PlayerChangedWorldEvent> {
        out(&format!("event changed-world(after) {} {} -> {}", e.player.get_name(), e.from_world.get_dimension(), e.to_world.get_dimension()));
        if RESEND.load(Ordering::Relaxed) {
            resend_names(&s);
            out("resend: names sent again from changed-world");
        }
        e
    }
}
impl EventHandler<PlayerRespawnEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<PlayerRespawnEvent>) -> EventData<PlayerRespawnEvent> {
        out(&format!("event respawn {} {} -> {} alive={}", e.player.get_name(), e.previous_world.get_dimension(), e.respawned_world.get_dimension(), e.alive));
        if RESEND.load(Ordering::Relaxed) {
            schedule_delayed_task(2, |s| {
                resend_names(&s);
                out("resend: names sent again 2 ticks after respawn");
            });
        }
        e
    }
}
impl EventHandler<PlayerGamemodeChangeEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<PlayerGamemodeChangeEvent>) -> EventData<PlayerGamemodeChangeEvent> {
        out(&format!("event gamemode {} {:?} -> {:?}", e.player.get_name(), e.previous_gamemode, e.new_gamemode));
        e
    }
}
impl EventHandler<PlayerResourcePackStatusEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<PlayerResourcePackStatusEvent>) -> EventData<PlayerResourcePackStatusEvent> {
        out(&format!("event pack-status {} id={} status={}", e.player.get_name(), e.pack_id, e.status));
        e
    }
}
impl EventHandler<ServerLoadEvent> for Ev {
    fn handle(&self, _s: Server, e: EventData<ServerLoadEvent>) -> EventData<ServerLoadEvent> {
        out(&format!("event server-load {:?}; pie ping -> {:?}", e.load_type, pie(&json!({"op": "ping"}))));
        e
    }
}
impl EventHandler<PlayerChatEvent> for Ev {
    fn handle(&self, server: Server, mut e: EventData<PlayerChatEvent>) -> EventData<PlayerChatEvent> {
        let mode = CHAT.load(Ordering::Relaxed);
        let name = e.player.get_name();
        out(&format!(
            "event chat from={name} msg={:?} recipients={} signature={} cancelled={} mode={mode}",
            e.message,
            e.recipients.len(),
            e.signature.as_ref().map_or(0, Vec::len),
            e.cancelled
        ));
        if mode == 0 {
            return e;
        }
        e.cancelled = true;
        if mode >= 2 {
            for r in server.get_all_players() {
                let rn = r.get_name();
                let cm = r.as_java().map(|j| j.get_settings().chat_mode);
                if !matches!(cm, Some(ChatMode::Enabled) | None) {
                    out(&format!("chat: {rn} skipped, chat-mode {cm:?}"));
                    continue;
                }
                let mut line = TextComponent::text("")
                    .add_child(
                        TextComponent::text("[Admin] ")
                            .color_named(NamedColor::Red)
                            .hover_show_text(TextComponent::text("Rank: Admin"))
                            .click_suggest_command(&format!("/msg {name} ")),
                    )
                    .add_child(TextComponent::text(&format!("{name}: ")))
                    .add_child(TextComponent::text(&e.message));
                if mode == 3 {
                    match TextComponent::from_json(&line.to_json()) {
                        Ok(c) => line = c,
                        Err(err) => {
                            out(&format!("chat: from_json failed: {err}"));
                            continue;
                        }
                    }
                }
                r.send_system_message(line, false);
                if e.message.contains(&format!("@{rn}")) {
                    r.play_sound(Sound::BlockNoteBlockPling, SoundCategory::Master, 1.0, 1.0);
                    out(&format!("chat: mention sound to {rn}"));
                }
            }
        }
        e
    }
}

struct TabTest;
impl Plugin for TabTest {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "tabtest".into(),
            version: "0.0.0".into(),
            authors: vec![],
            description: "Probe for the PumboTabasco live tests".into(),
            dependencies: vec![],
            permissions: vec![],
        }
    }

    fn on_load(&self, context: Context) -> Result<(), String> {
        let _ = context.register_permission(&Permission {
            node: "tabtest:use".into(),
            description: "tabtest".into(),
            default: PermissionDefault::Deny,
            children: vec![],
        });
        let command = Command::new(&["tt".to_string()], "tabtest probe")
            .then(CommandNode::argument("args", &ArgumentType::String(StringType::Greedy)).execute(Tt));
        context.register_command(command, "tabtest:use");
        context.register_event_handler::<PlayerJoinEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerLeaveEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerChangeWorldEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerChangedWorldEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerRespawnEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerGamemodeChangeEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerResourcePackStatusEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<ServerLoadEvent, _>(Ev, EventPriority::Normal, false)?;
        context.register_event_handler::<PlayerChatEvent, _>(Ev, EventPriority::Normal, true)?;
        out("loaded");
        Ok(())
    }

    fn handle_ipc_message(&self, _sender: String, message: Vec<u8>) -> Result<Vec<u8>, String> {
        let v: Value = serde_json::from_slice(&message).map_err(|e| e.to_string())?;
        if v.get("op").and_then(Value::as_str) != Some("on_request") {
            return Err("unsupported op".into());
        }
        let n = ON_REQUEST.fetch_add(1, Ordering::Relaxed) + 1;
        let reply = match v.get("name").and_then(Value::as_str) {
            Some("x") => json!({"ok": true, "on_request": {"value": format!("X{n}")}}),
            _ => json!({"ok": true, "on_request": {}}),
        };
        serde_json::to_vec(&reply).map_err(|e| e.to_string())
    }
}

register_plugin!(TabTest);
