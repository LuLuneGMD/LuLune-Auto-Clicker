//! Why a run ended. Sent to the UI as `{ "kind": ..., ...details }` and turned
//! into localized text there.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum StopReason {
    /// The hotkey, the UI button or the tray menu.
    User,
    ClickLimit {
        clicks: u64,
    },
    TimeLimit {
        seconds: f64,
    },
    Corner,
    Edge,
    Zone {
        name: String,
    },
    /// A Start zone run ends when the cursor leaves the zone.
    LeftStartZone {
        name: String,
    },
    TaskSwitcher,
    /// Whitelist mode and the foreground app is not listed.
    ProcessNotAllowed {
        name: String,
    },
    /// Blacklist mode and the foreground app is listed.
    ProcessBlocked {
        name: String,
    },
    PointsComplete,
    MasterSwitchOff,
    /// The OS refused our input (e.g. permission revoked).
    InputFailed {
        detail: String,
    },
    /// Settings that the run depends on were changed.
    SettingsChanged,
    Shutdown,
}

impl StopReason {
    /// Stops the user asked for are not worth a banner.
    pub fn is_user(&self) -> bool {
        matches!(self, StopReason::User | StopReason::Shutdown | StopReason::SettingsChanged)
    }

    /// English text, used in logs and the tray tooltip.
    pub fn describe(&self) -> String {
        match self {
            StopReason::User => "Stopped".into(),
            StopReason::ClickLimit { clicks } => format!("Click limit reached ({clicks} clicks)"),
            StopReason::TimeLimit { seconds } => format!("Time limit reached ({seconds:.1} s)"),
            StopReason::Corner => "Cursor reached a screen corner".into(),
            StopReason::Edge => "Cursor reached a screen edge".into(),
            StopReason::Zone { name } => format!("Cursor entered stop zone \"{name}\""),
            StopReason::LeftStartZone { name } => format!("Cursor left start zone \"{name}\""),
            StopReason::TaskSwitcher => "Task switcher opened".into(),
            StopReason::ProcessNotAllowed { name } => format!("{name} is not in the allowed apps"),
            StopReason::ProcessBlocked { name } => format!("{name} is in the blocked apps"),
            StopReason::PointsComplete => "All click points done".into(),
            StopReason::MasterSwitchOff => "Master switch turned off".into(),
            StopReason::InputFailed { detail } => format!("The system refused input: {detail}"),
            StopReason::SettingsChanged => "Settings changed".into(),
            StopReason::Shutdown => "App closed".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_a_kind_tag() {
        let json = serde_json::to_value(StopReason::Zone { name: "Chat".into() }).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "zone", "name": "Chat"}));
        let json = serde_json::to_value(StopReason::User).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "user"}));
        assert!(StopReason::User.is_user());
        assert!(!StopReason::Corner.is_user());
        assert_eq!(StopReason::ClickLimit { clicks: 3 }.describe(), "Click limit reached (3 clicks)");
    }
}
