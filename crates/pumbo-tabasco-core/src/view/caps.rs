//! What Pumpkin shows through the plugin API v0.1.

use crate::api::{Caps, Delivery};

impl Caps {
    /// Pumpkin 0.2.x: the player list is per world (T3, T7), name tags live
    /// on the scoreboard of each viewer (T2), and the server turns texts for
    /// Bedrock only in bars, the action bar and chat (D4).
    pub fn pumpkin() -> Caps {
        use Delivery::{EveryViewer, Nobody, TargetWorld, Viewer};
        Caps {
            // header, tab name, tab order, name tag, sidebar, bar, action bar, chat
            java: [Viewer, TargetWorld, TargetWorld, EveryViewer, Viewer, Viewer, Viewer, Viewer],
            bedrock: [Nobody, Nobody, Nobody, Nobody, Nobody, Viewer, Viewer, Viewer],
            tab_names_lost_on_world_change: true,
            stale_entries_on_world_change: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::api::{Caps, Delivery, Edition, Kind};

    #[test]
    fn pumpkin_shows_tab_names_per_world() {
        let caps = Caps::pumpkin();
        assert_eq!(caps.delivery(Edition::Java, Kind::TabName), Delivery::TargetWorld);
        assert_eq!(caps.delivery(Edition::Java, Kind::TabOrder), Delivery::TargetWorld);
        assert_eq!(caps.delivery(Edition::Java, Kind::Nametag), Delivery::EveryViewer);
        assert_eq!(caps.delivery(Edition::Java, Kind::HeaderFooter), Delivery::Viewer);
        assert!(caps.tab_names_lost_on_world_change);
    }

    #[test]
    fn bedrock_viewer_gets_bars_action_bar_and_chat_only() {
        let caps = Caps::pumpkin();
        let shown: Vec<Kind> =
            Kind::ALL.into_iter().filter(|k| caps.delivery(Edition::Bedrock, *k) != Delivery::Nobody).collect();
        assert_eq!(shown, [Kind::Bar, Kind::ActionBar, Kind::Chat]);
        assert!(Kind::ALL.into_iter().all(|k| caps.delivery(Edition::Java, k) != Delivery::Nobody));
    }
}
