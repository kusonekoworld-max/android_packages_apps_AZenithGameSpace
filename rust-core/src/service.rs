//! Service-side handler for `IAZenithService`, as a pure data layer.
//!
//! The real binder thread lives in the daemon; this module is the decision
//! logic the daemon calls into, separated from the transport so it can be
//! tested without a binder driver. It also defines what the app is allowed to
//! ask for, which is the contract the GameSpace UI has to respect.

use std::collections::BTreeMap;

use crate::daemon::TaskName;
use crate::game::GameRegistry;
use crate::property::{is_truthy, Toggle};

/// Everything the daemon tracks, addressed by key. Config keys follow the
/// daemon's allow-list: `[A-Za-z_]+` only, no dots, no shell characters.
#[derive(Clone, Debug, Default)]
pub struct ServiceState {
    pub disabled: bool,
    pub config: BTreeMap<String, String>,
    pub games: GameRegistry,
    tasks: BTreeMap<String, TaskOutput>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskOutput {
    pub lines: Vec<String>,
    pub exit_code: Option<i32>,
}

impl TaskOutput {
    pub fn is_running(&self) -> bool {
        self.exit_code.is_none()
    }

    /// The app polls this string; `##DONE <code>` marks the end.
    pub fn render(&self) -> String {
        let mut out = self.lines.join("\n");
        if let Some(code) = self.exit_code {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("##DONE {code}"));
        }
        out
    }
}

/// Keys the daemon accepts over `setConfig`. Anything else is rejected, which
/// is what stopped the old app's dead toggles from doing anything at all.
pub fn is_valid_config_key(key: &str) -> bool {
    !key.is_empty()
        && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && Toggle::ALL.iter().any(|t| t.as_str() == key)
        || matches!(
            key,
            "AIenabled" | "manual_profile" | "disablethermal" | "showtoast" | "force_sidepanel"
        )
}

impl ServiceState {
    pub fn new() -> Self {
        ServiceState::default()
    }

    pub fn set_config(&mut self, key: &str, value: &str) -> bool {
        if !is_valid_config_key(key) {
            return false;
        }
        self.config.insert(key.to_string(), value.to_string());
        true
    }

    pub fn get_config(&self, key: &str) -> Option<&str> {
        self.config.get(key).map(|s| s.as_str())
    }

    pub fn toggle(&mut self, toggle: Toggle, on: bool) -> bool {
        self.set_config(toggle.as_str(), if on { "1" } else { "0" })
    }

    pub fn is_toggle_on(&self, toggle: Toggle) -> bool {
        self.get_config(toggle.as_str()).map(|v| is_truthy(v)).unwrap_or(false)
    }

    pub fn add_game(&mut self, pkg: &str) -> bool {
        self.games.add(pkg)
    }

    pub fn remove_game(&mut self, pkg: &str) -> bool {
        self.games.remove(pkg)
    }

    pub fn games_json(&self) -> String {
        self.games.to_json()
    }

    /// Start a background task. Rejected when the name is not allow-listed,
    /// the argument is not a node name, or the same task is still running.
    pub fn start_task(&mut self, name: &str, arg: &str) -> bool {
        let Some(task) = TaskName::from_str(name) else {
            return false;
        };
        if !TaskName::is_valid_arg(arg) {
            return false;
        }
        if self.tasks.get(name).is_some_and(|t| t.is_running()) {
            return false;
        }
        let entry = self.tasks.entry(name.to_string()).or_default();
        *entry = TaskOutput {
            lines: vec![format!("task {} started", task.as_str())],
            exit_code: None,
        };
        true
    }

    pub fn task_output(&self, name: &str) -> String {
        match self.tasks.get(name) {
            Some(t) if TaskName::from_str(name).is_some() => t.render(),
            _ => String::new(),
        }
    }

    pub fn finish_task(&mut self, name: &str, code: i32) -> bool {
        match self.tasks.get_mut(name) {
            Some(t) if TaskName::from_str(name).is_some() && t.is_running() => {
                t.exit_code = Some(code);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_keys_are_allow_listed() {
        let mut st = ServiceState::new();
        assert!(st.set_config("litemode", "1"));
        assert!(st.set_config("renderer", "skiavk"));
        assert!(st.set_config("manual_profile", "2"));
        assert!(!st.set_config("not_a_toggle", "1"));
        assert!(!st.set_config("bad;key", "1"));
        assert!(!st.set_config("", "1"));
        assert_eq!(st.get_config("litemode"), Some("1"));
    }

    #[test]
    fn toggle_helpers() {
        let mut st = ServiceState::new();
        assert!(st.toggle(Toggle::Dnd, true));
        assert!(st.is_toggle_on(Toggle::Dnd));
        assert!(st.toggle(Toggle::Dnd, false));
        assert!(!st.is_toggle_on(Toggle::Dnd));
    }

    #[test]
    fn task_lifecycle() {
        let mut st = ServiceState::new();
        assert!(st.start_task("bypass_check", ""));
        assert!(!st.start_task("bypass_check", ""));
        assert!(st.task_output("bypass_check").is_empty() == false);
        assert!(st.finish_task("bypass_check", 0));
        assert!(st.task_output("bypass_check").contains("##DONE 0"));
        // A finished task can be started again; a running one cannot.
        assert!(st.start_task("bypass_check", ""));
        assert!(!st.start_task("bypass_check", ""));
    }

    #[test]
    fn task_name_and_arg_are_validated() {
        let mut st = ServiceState::new();
        assert!(!st.start_task("rm -rf", ""));
        assert!(!st.start_task("bypass_check", "bad arg"));
        assert!(!st.start_task("bypass_test", &"x".repeat(65)));
        assert_eq!(st.task_output("rm -rf"), "");
    }

    #[test]
    fn games_json_roundtrip() {
        let mut st = ServiceState::new();
        st.add_game("com.example.game");
        let json = st.games_json();
        let back = GameRegistry::from_json(&json).unwrap();
        assert!(back.contains("com.example.game"));
    }
}
