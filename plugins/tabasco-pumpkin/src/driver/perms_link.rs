//! The link to PumboPerms: found by `hello` from the
//! tick task, the first one 1 s after the start and then every 10 s while it
//! is missing, and before the first `fill`. Protocol 1 with `fill` makes it
//! the source of the `pumboperms_*` keys; another protocol is one warning and
//! the keys go through PumpkinPIE. A busy PumboPerms is there, only busy.

use pumbo_common::id::Uuid;
use tabasco_core::api::ValueReply;
use tabasco_core::perms::{self, Answer, Filled, Hello};

use super::host::{Host, IpcReply, Level};

/// The first `hello` after the start, and between them while it is missing.
pub const FIRST_MS: u64 = 1_000;
pub const ABSENT_MS: u64 = 10_000;
/// A busy PumboPerms gets the next `hello` this soon.
pub const BUSY_MS: u64 = 1_000;

/// What the plugin knows of PumboPerms.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Seen {
    #[default]
    NotYet,
    Missing,
    /// `passive`: it answers from what a proxy decides.
    Ready {
        version: String,
        passive: bool,
    },
    /// Another protocol, or no `fill`: why.
    Other(String),
}

#[derive(Debug, Default)]
pub struct PermsLink {
    pub seen: Seen,
    next_ms: Option<u64>,
}

fn answer(reply: &IpcReply) -> Answer<'_> {
    match reply {
        IpcReply::Missing => Answer::Missing,
        IpcReply::Failed(why) => Answer::Failed(why),
        IpcReply::Bytes(bytes) => Answer::Bytes(bytes),
    }
}

impl PermsLink {
    /// From the tick task.
    pub async fn check(&mut self, host: &mut impl Host, now_ms: u64) {
        let next = *self.next_ms.get_or_insert(now_ms + FIRST_MS);
        if now_ms >= next && matches!(self.seen, Seen::NotYet | Seen::Missing) {
            self.hello(host, now_ms).await;
        }
    }

    async fn hello(&mut self, host: &mut impl Host, now_ms: u64) {
        let reply = host.ipc(perms::PLUGIN, &perms::hello()).await;
        if reply == IpcReply::Failed(perms::BUSY.into()) {
            self.next_ms = Some(now_ms + BUSY_MS);
            return;
        }
        self.next_ms = Some(now_ms + ABSENT_MS);
        self.seen = match perms::hello_answer(answer(&reply)) {
            Hello::Missing => Seen::Missing,
            Hello::Ready { version, passive } => {
                let how = if passive { "from what the proxy decides" } else { "from its own data" };
                host.log(
                    Level::Info,
                    &format!("TabascoUI asks PumboPerms {version} for ranks directly; it answers {how}"),
                );
                Seen::Ready { version, passive }
            }
            Hello::Other(why) => {
                let line = format!(
                    "TabascoUI: PumboPerms answers in another way ({why}); its placeholders go through PumpkinPIE until /ui reload"
                );
                host.log(Level::Warn, &line);
                Seen::Other(why)
            }
        };
    }

    /// `/ui reload`: another try with a PumboPerms of another protocol.
    pub fn reset(&mut self) {
        if matches!(self.seen, Seen::Other(_)) {
            self.seen = Seen::NotYet;
            self.next_ms = None;
        }
    }

    /// The answers to `keys` of one player in one `fill`, or `None` when
    /// PumboPerms does not answer them (missing, gone or another protocol).
    pub async fn fill(
        &mut self,
        host: &mut impl Host,
        now_ms: u64,
        player: Uuid,
        world: &str,
        keys: &[String],
    ) -> Option<Vec<ValueReply>> {
        if self.seen == Seen::NotYet {
            self.hello(host, now_ms).await;
        }
        if !matches!(self.seen, Seen::Ready { .. }) {
            return None;
        }
        let reply = host.ipc(perms::PLUGIN, &perms::fill(&player.to_string(), world, keys)).await;
        match perms::fill_answer(answer(&reply), keys) {
            Filled::Replies(replies) => Some(replies),
            Filled::Missing => {
                self.seen = Seen::Missing;
                self.next_ms = Some(now_ms + ABSENT_MS);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeHost;
    use crate::testing::block_on;
    use crate::testing::fake_perms::{FakePerms, PermsMode};

    fn keys() -> Vec<String> {
        vec!["%pumboperms_prefix%".into(), "%pumboperms_weight%".into()]
    }

    /// A server with Alfa, and PumboPerms giving her a rank.
    fn alfa(perms: Option<FakePerms>) -> (FakeHost, Uuid) {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        host.perms = perms.map(|mut p| {
            p.rank("Alfa", "&c[Admin]", 100);
            p
        });
        (host, alfa)
    }

    fn lines(host: &FakeHost, level: Level, about: &str) -> usize {
        host.log.iter().filter(|(l, line)| *l == level && line.contains(about)).count()
    }

    #[test]
    fn hello_is_asked_before_the_first_fill() {
        let (mut host, alfa) = alfa(Some(FakePerms::default()));
        let mut link = PermsLink::default();
        let got = block_on(link.fill(&mut host, 0, alfa, "world", &keys()));
        assert_eq!(got, Some(vec![ValueReply::Value("&c[Admin]".into()), ValueReply::Value("100".into())]));
        let perms = host.perms.as_ref().expect("loaded");
        assert_eq!((perms.hellos, perms.fills.len()), (1, 1));
        assert_eq!(perms.fills.first().map(|(_, world, _)| world.as_str()), Some("world"));
    }

    #[test]
    fn other_protocol_of_pumboperms_warns_once() {
        let (mut host, alfa) = alfa(Some(FakePerms { protocol: 2, ..FakePerms::default() }));
        let mut link = PermsLink::default();
        for now in [1_000, 20_000, 40_000] {
            block_on(link.check(&mut host, now));
            assert_eq!(block_on(link.fill(&mut host, now, alfa, "world", &keys())), None, "the keys go elsewhere");
        }
        assert_eq!(lines(&host, Level::Warn, "PumboPerms answers in another way (protocol 2)"), 1, "{:?}", host.log);
        assert_eq!(host.perms.as_ref().map(|p| p.fills.len()), Some(0));
    }

    #[test]
    fn passive_pumboperms_writes_one_line() {
        let (mut host, alfa) = alfa(Some(FakePerms { passive: true, ..FakePerms::default() }));
        let mut link = PermsLink::default();
        block_on(link.check(&mut host, 0));
        for now in [1_000, 11_000, 21_000] {
            block_on(link.check(&mut host, now));
            block_on(link.fill(&mut host, now, alfa, "world", &keys()));
        }
        assert_eq!(lines(&host, Level::Info, "it answers from what the proxy decides"), 1, "{:?}", host.log);
        assert_eq!(link.seen, Seen::Ready { version: "1.0.2".into(), passive: true });
    }

    #[test]
    fn missing_pumboperms_is_asked_again_later() {
        let (mut host, alfa) = alfa(None);
        let mut link = PermsLink::default();
        block_on(link.check(&mut host, 0));
        block_on(link.check(&mut host, 1_000));
        assert_eq!(link.seen, Seen::Missing);
        assert_eq!(block_on(link.fill(&mut host, 2_000, alfa, "world", &keys())), None);
        host.perms = Some(FakePerms::default());
        block_on(link.check(&mut host, 10_999));
        assert_eq!(host.perms.as_ref().map(|p| p.hellos), Some(0), "not before 10 s");
        block_on(link.check(&mut host, 11_000));
        assert!(matches!(link.seen, Seen::Ready { .. }), "{:?}", link.seen);
    }

    #[test]
    fn busy_pumboperms_is_not_treated_as_missing() {
        let (mut host, alfa) = alfa(Some(FakePerms::default()));
        let mut link = PermsLink::default();
        block_on(link.check(&mut host, 0));
        block_on(link.check(&mut host, 1_000));
        if let Some(perms) = host.perms.as_mut() {
            perms.mode = PermsMode::Busy;
        }
        assert_eq!(block_on(link.fill(&mut host, 2_000, alfa, "world", &keys())), Some(vec![ValueReply::Later; 2]));
        assert!(matches!(link.seen, Seen::Ready { .. }), "{:?}", link.seen);
        if let Some(perms) = host.perms.as_mut() {
            perms.mode = PermsMode::Gone;
        }
        assert_eq!(block_on(link.fill(&mut host, 3_000, alfa, "world", &keys())), None);
        assert_eq!(link.seen, Seen::Missing);
    }
}
