//! Client model for `vendor.azenith.IAZenithService` (the ROM-integrated
//! daemon, interface version 5).
//!
//! The Android side binds to the service through the platform binder; this
//! crate owns the data model and the rules: which transaction codes exist,
//! which task names are allowed, how the state file is parsed, and what the
//! reconnect/backoff loop should do. The JNI/binder shell in the app calls
//! into these types instead of keeping its own copy.

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const SERVICE_NAME: &str = "vendor.azenith.IAZenithService/default";
pub const INTERFACE_VERSION: i32 = 5;

/// Transaction codes for `IAZenithService` v5. Declaration order in the
/// .aidl is the transaction order, so this list must stay in sync with
/// `Cargo/aidl/vendor/azenith/IAZenithService.aidl` and any generated stub.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Transaction {
    GetApiVersion = 1,
    SetDisabled,
    IsDisabled,
    SetConfig,
    AddGame,
    RemoveGame,
    GetGames,
    GetState,
    GetConfig,
    GetGameConfigs,
    SetGameConfig,
    RemoveGameConfig,
    RescanGames,
    StartTask,
    GetTaskOutput,
}

/// Background tasks the daemon will actually run. Anything else is rejected
/// by `daemon/tasks.rs`; the app must not offer controls for the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TaskName {
    BypassList,
    BypassCheck,
    BypassTest,
    BypassRestore,
    MaliCheck,
}

impl TaskName {
    pub const ALL: &'static [TaskName] = &[
        TaskName::BypassList,
        TaskName::BypassCheck,
        TaskName::BypassTest,
        TaskName::BypassRestore,
        TaskName::MaliCheck,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            TaskName::BypassList => "bypass_list",
            TaskName::BypassCheck => "bypass_check",
            TaskName::BypassTest => "bypass_test",
            TaskName::BypassRestore => "bypass_restore",
            TaskName::MaliCheck => "mali_check",
        }
    }

    pub fn from_str(raw: &str) -> Option<TaskName> {
        TaskName::ALL.iter().copied().find(|t| t.as_str() == raw)
    }

    /// The daemon restricts task arguments to node names: <= 64 chars of
    /// `[A-Za-z0-9_.-]`. The app enforces the same limit before calling.
    pub fn is_valid_arg(arg: &str) -> bool {
        arg.len() <= 64
            && arg.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
    }
}

/// Parsed `API/device_info.toml`, the daemon's state file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonState {
    pub profile: String,
    pub active_app: Option<String>,
    pub screen: String,
    pub battery_saver: String,
    pub zen_mode: String,
    pub battery_level: i32,
    pub charging: String,
}

impl DaemonState {
    /// The file is a flat `key = "value"` list written by the daemon. Parsing
    /// is deliberately forgiving: unknown keys are skipped, quotes are
    /// stripped, and a missing key falls back to the default.
    pub fn parse(raw: &str) -> DaemonState {
        let mut values: HashMap<String, String> = HashMap::new();
        for line in raw.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some(eq) = line.find('=') else { continue };
            let key = line[..eq].trim();
            let value = line[eq + 1..].trim().trim_matches('"');
            values.insert(key.to_string(), value.to_string());
        }
        let active = values
            .get("active_app")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != "NULL")
            .map(|s| s.to_string());
        DaemonState {
            profile: values.get("profile").cloned().unwrap_or_default(),
            active_app: active,
            screen: values.get("screen").cloned().unwrap_or_default(),
            battery_saver: values.get("battery_saver").cloned().unwrap_or_default(),
            zen_mode: values.get("zen_mode").cloned().unwrap_or_default(),
            battery_level: values
                .get("battery_level")
                .and_then(|s| s.parse().ok())
                .unwrap_or(-1),
            charging: values.get("charging").cloned().unwrap_or_default(),
        }
    }
}

/// Reconnect policy for the binder client. The old app retried on a fixed
/// timer whether or not the daemon was up; this backs off so a dead daemon
/// does not cost battery.
#[derive(Clone, Copy, Debug)]
pub struct ReconnectPolicy {
    pub initial: Duration,
    pub max: Duration,
    pub factor: f64,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        ReconnectPolicy {
            initial: Duration::from_millis(500),
            max: Duration::from_secs(30),
            factor: 2.0,
        }
    }
}

impl ReconnectPolicy {
    /// The sequence of delays between attempts, capped at `max`.
    pub fn delays(&self) -> impl Iterator<Item = Duration> + '_ {
        let mut current = self.initial;
        std::iter::from_fn(move || {
            let out = current;
            let next = current.mul_f64(self.factor);
            current = if next > self.max { self.max } else { next };
            Some(out)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_parses_daemon_file() {
        let raw = "# state (auto-generated, do not edit manually)\n\
                   profile = \"performance\"\n\
                   active_app = \"com.example.game\"\n\
                   screen = \"on\"\n\
                   battery_saver = \"off\"\n\
                   zen_mode = \"off\"\n\
                   battery_level = 88\n\
                   charging = \"discharging\"\n";
        let st = DaemonState::parse(raw);
        assert_eq!(st.profile, "performance");
        assert_eq!(st.active_app.as_deref(), Some("com.example.game"));
        assert_eq!(st.battery_level, 88);
        assert_eq!(st.charging, "discharging");
    }

    #[test]
    fn state_handles_empty_active_app() {
        let st = DaemonState::parse("profile = \"balanced\"\nactive_app = \"NULL\"\n");
        assert_eq!(st.profile, "balanced");
        assert_eq!(st.active_app, None);
    }

    #[test]
    fn state_tolerates_garbage() {
        let st = DaemonState::parse("this is not toml\n\n=\n");
        assert_eq!(st.profile, "");
        assert_eq!(st.active_app, None);
        assert_eq!(st.screen, "");
    }

    #[test]
    fn task_names_roundtrip() {
        for t in TaskName::ALL {
            assert_eq!(TaskName::from_str(t.as_str()), Some(*t));
        }
        assert_eq!(TaskName::from_str("rm -rf"), None);
    }

    #[test]
    fn task_args_are_restricted() {
        assert!(TaskName::is_valid_arg(""));
        assert!(TaskName::is_valid_arg("node_1.2-3"));
        assert!(!TaskName::is_valid_arg(&"x".repeat(65)));
        assert!(!TaskName::is_valid_arg("a b"));
        assert!(!TaskName::is_valid_arg(";rm"));
    }

    #[test]
    fn reconnect_backs_off() {
        let p = ReconnectPolicy::default();
        let mut delays = p.delays();
        assert_eq!(delays.next(), Some(Duration::from_millis(500)));
        assert_eq!(delays.next(), Some(Duration::from_secs(1)));
        assert_eq!(delays.next(), Some(Duration::from_secs(2)));
        let mut last = Duration::ZERO;
        for d in p.delays().take(20) {
            assert!(d >= last);
            assert!(d <= p.max);
            last = d;
        }
        assert_eq!(last, p.max);
    }

    #[test]
    fn transaction_codes_are_dense() {
        let codes = [
            Transaction::GetApiVersion as i32,
            Transaction::SetDisabled as i32,
            Transaction::IsDisabled as i32,
            Transaction::SetConfig as i32,
            Transaction::AddGame as i32,
            Transaction::RemoveGame as i32,
            Transaction::GetGames as i32,
            Transaction::GetState as i32,
            Transaction::GetConfig as i32,
            Transaction::GetGameConfigs as i32,
            Transaction::SetGameConfig as i32,
            Transaction::RemoveGameConfig as i32,
            Transaction::RescanGames as i32,
            Transaction::StartTask as i32,
            Transaction::GetTaskOutput as i32,
        ];
        for (i, c) in codes.iter().enumerate() {
            assert_eq!(*c, (i + 1) as i32);
        }
    }
}
