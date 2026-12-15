//! The gates of the other Pumbo plugins for a chat message. PumboAuth and
//! PumboFilter hold a player who has not logged in or
//! passed the check yet (`holding`), PumboBans a muted one (`check`). The
//! message of a held player is left to the plugin that holds it, also when
//! the answer is unclear; a plugin that is not installed holds nobody. The
//! messages are the shared ones of `pumbo-common`, the same PumboAuth and
//! PumboFilter send each other.

use pumbo_common::bans;
use pumbo_common::gate::{self, Hold};
use pumbo_common::id::Uuid;

use super::host::{HostBase, IpcReply};

/// The gate plugins that answer `holding`.
const GATES: [&str; 2] = ["pumboauth", "pumbofilter"];

/// The plugin that keeps `player` from chatting now; `None` when every one
/// that is installed lets him.
pub async fn holder(host: &mut impl HostBase, player: Uuid) -> Option<&'static str> {
    let uuid = player.to_string();
    for name in GATES {
        match host.ipc(name, &gate::holding_request(&uuid)).await {
            IpcReply::Missing => {}
            IpcReply::Bytes(answer) if gate::parse_holding(&answer) == Hold::Free => {}
            IpcReply::Bytes(_) | IpcReply::Failed(_) => return Some(name),
        }
    }
    let check = bans::Request::Check { uuid: Some(uuid), name: None, ip: None };
    match host.ipc(bans::PLUGIN, &check.to_bytes()).await {
        IpcReply::Missing => None,
        IpcReply::Bytes(answer) if bans::parse_check(&answer).is_ok_and(|a| a.mute.is_none()) => None,
        IpcReply::Bytes(_) | IpcReply::Failed(_) => Some(bans::PLUGIN),
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::bans;
    use pumbo_common::gate::{self, Hold};
    use serde_json::json;

    use super::*;
    use crate::driver::host::IpcReply;
    use crate::testing::FakeHost;
    use crate::testing::block_on;

    const AUTH: &str = "pumboauth";
    const FILTER: &str = "pumbofilter";

    fn host(plugins: &[(&str, IpcReply)]) -> FakeHost {
        let mut host = FakeHost::new();
        host.others = plugins.iter().map(|(name, reply)| (name.to_string(), reply.clone())).collect();
        host
    }

    fn holding(state: Hold) -> IpcReply {
        IpcReply::Bytes(gate::holding_answer(state))
    }

    /// The answer of PumboBans to `check`, with a mute or without one.
    fn check(muted: bool) -> IpcReply {
        let mute = muted.then(|| {
            json!({ "id": 1, "kind": "mute", "target": "Alfa", "reason": "spam", "operator": "Console", "created": 0 })
        });
        IpcReply::Bytes(json!({ "ok": true, "ban": null, "mute": mute, "warnings": 0 }).to_string().into_bytes())
    }

    #[test]
    fn held_player_is_left_to_the_other_plugin() {
        let alfa = FakeHost::uuid_of("Alfa");
        for gate in [AUTH, FILTER] {
            let mut host =
                host(&[(AUTH, holding(Hold::Free)), (FILTER, holding(Hold::Free)), (gate, holding(Hold::Holding))]);
            assert_eq!(block_on(holder(&mut host, alfa)), Some(gate));
            let asked = host.others_got.iter().any(|(to, message)| {
                to == gate && gate::parse_request(message) == Ok(gate::Request::Holding { uuid: alfa.to_string() })
            });
            assert!(asked, "{gate}: {:?}", host.others_got);
        }
        let mut free =
            host(&[(AUTH, holding(Hold::Free)), (FILTER, holding(Hold::Free)), (bans::PLUGIN, check(false))]);
        assert_eq!(block_on(holder(&mut free, alfa)), None);
    }

    #[test]
    fn muted_player_is_left_to_the_other_plugin() {
        let alfa = FakeHost::uuid_of("Alfa");
        let mut host = host(&[(bans::PLUGIN, check(true))]);
        assert_eq!(block_on(holder(&mut host, alfa)), Some(bans::PLUGIN));
        let wanted = bans::Request::Check { uuid: Some(alfa.to_string()), name: None, ip: None };
        let asked = host.others_got.iter().any(|(_, message)| bans::Request::parse(message) == Ok(wanted.clone()));
        assert!(asked, "{:?}", host.others_got);
    }

    #[test]
    fn missing_plugin_holds_nobody() {
        let mut bare = FakeHost::new();
        assert_eq!(block_on(holder(&mut bare, FakeHost::uuid_of("Alfa"))), None);
        let mut filter = host(&[(FILTER, holding(Hold::Free))]);
        assert_eq!(block_on(holder(&mut filter, FakeHost::uuid_of("Alfa"))), None);
    }

    #[test]
    fn unknown_answer_leaves_the_event_alone() {
        let alfa = FakeHost::uuid_of("Alfa");
        let unknown = [
            holding(Hold::Unknown),
            IpcReply::Bytes(gate::error_answer("bad request")),
            IpcReply::Bytes(b"nope".to_vec()),
            IpcReply::Failed("PumboAuth is busy".into()),
        ];
        for gate in [AUTH, FILTER] {
            for answer in &unknown {
                let mut host = host(&[(gate, answer.clone())]);
                assert_eq!(block_on(holder(&mut host, alfa)), Some(gate), "{gate}: {answer:?}");
            }
        }
        // PumboBans with `ipc.allow-queries` off answers with an error.
        let refused = IpcReply::Bytes(gate::error_answer("queries are disabled (ipc.allow-queries)"));
        for answer in [refused, IpcReply::Bytes(b"nope".to_vec()), IpcReply::Failed("trap".into())] {
            let mut host = host(&[(bans::PLUGIN, answer.clone())]);
            assert_eq!(block_on(holder(&mut host, alfa)), Some(bans::PLUGIN), "{answer:?}");
        }
    }
}
