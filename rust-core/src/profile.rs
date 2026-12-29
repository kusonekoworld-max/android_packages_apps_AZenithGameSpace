//! Profile engine: the decision table the daemon applies.
//!
//! Mode numbers are the wire format of `API/current_profile`:
//! 0 initialize, 1 performance, 2 balanced, 3 eco. The daemon also treats
//! `disabletweak=1` as "no profile may be applied", which is a state the UI
//! has to model too or its switches lie about what is running.

use serde::{Deserialize, Serialize};

use crate::property::{is_truthy, Toggle};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ProfileMode {
    Initialize = 0,
    Performance = 1,
    Balanced = 2,
    Eco = 3,
}

impl ProfileMode {
    pub const ALL: &'static [ProfileMode] = &[
        ProfileMode::Performance,
        ProfileMode::Balanced,
        ProfileMode::Eco,
    ];

    pub fn from_raw(raw: i64) -> Option<ProfileMode> {
        match raw {
            0 => Some(ProfileMode::Initialize),
            1 => Some(ProfileMode::Performance),
            2 => Some(ProfileMode::Balanced),
            3 => Some(ProfileMode::Eco),
            _ => None,
        }
    }

    /// The app's profile selector uses string ids.
    pub fn from_id(id: &str) -> Option<ProfileMode> {
        match id.trim() {
            "0" => Some(ProfileMode::Initialize),
            "1" => Some(ProfileMode::Performance),
            "2" => Some(ProfileMode::Balanced),
            "3" => Some(ProfileMode::Eco),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ProfileMode::Initialize => "0",
            ProfileMode::Performance => "1",
            ProfileMode::Balanced => "2",
            ProfileMode::Eco => "3",
        }
    }

    pub fn as_raw(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        match self {
            ProfileMode::Initialize => "initialize",
            ProfileMode::Performance => "performance",
            ProfileMode::Balanced => "balanced",
            ProfileMode::Eco => "eco",
        }
    }
}

/// What the daemon should currently be doing. Derived from the properties the
/// daemon itself reads, so the UI can show the truth rather than a guess.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileEngine {
    /// `persist.sys.azenithIntg.disabletweak == "1"`: no profile is applied.
    pub disable_tweak: bool,
    /// `persist.sys.azenithConfIntg.AIenabled == "0"`: manual mode.
    pub manual_mode: bool,
    /// `persist.sys.azenithConfIntg.manual_profile`, only honoured in manual mode.
    pub manual_profile: Option<ProfileMode>,
}

impl Default for ProfileEngine {
    fn default() -> Self {
        ProfileEngine {
            disable_tweak: false,
            manual_mode: false,
            manual_profile: None,
        }
    }
}

impl ProfileEngine {
    pub fn from_props(get: impl Fn(&str) -> String) -> ProfileEngine {
        let disable_tweak = is_truthy(&get(crate::property::PROP_DISABLE_TWEAK));
        let manual_mode = !is_truthy(&get(crate::property::PROP_AI_ENABLED));
        let manual_profile = if manual_mode {
            ProfileMode::from_id(&get(crate::property::PROP_MANUAL_PROFILE))
        } else {
            None
        };
        ProfileEngine { disable_tweak, manual_mode, manual_profile }
    }

    /// `None` when the daemon is free to pick its own profile (auto mode, or
    /// manual mode without a forced profile).
    pub fn effective_profile(&self) -> Option<ProfileMode> {
        if self.disable_tweak {
            return None;
        }
        if self.manual_mode {
            self.manual_profile
        } else {
            None
        }
    }

    /// Apply a profile selection the way `AZenithControl.applyProfile` does:
    /// "0" disables tweaking, "1".."3" enable tweaking and force the profile.
    /// Returns the properties to set, in order.
    pub fn selection_updates(&self, id: &str) -> Vec<(String, String)> {
        match ProfileMode::from_id(id) {
            Some(ProfileMode::Initialize) | None => vec![],
            Some(mode) => {
                let mut updates = vec![];
                if self.disable_tweak {
                    updates.push((
                        crate::property::PROP_DISABLE_TWEAK.to_string(),
                        "0".to_string(),
                    ));
                }
                if self.manual_mode {
                    updates.push((
                        crate::property::PROP_MANUAL_PROFILE.to_string(),
                        mode.id().to_string(),
                    ));
                }
                updates
            }
        }
    }

    /// Whether a given toggle has any effect right now. `disabletweak=1`
    /// makes every tweak toggle a no-op, which is exactly the class of dead
    /// control the old app kept showing.
    pub fn toggle_is_live(&self, _toggle: Toggle) -> bool {
        !self.disable_tweak
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn engine_from(pairs: &[(&str, &str)]) -> ProfileEngine {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        ProfileEngine::from_props(|k| map.get(k).cloned().unwrap_or_default())
    }

    #[test]
    fn auto_mode_has_no_forced_profile() {
        let e = engine_from(&[(crate::property::PROP_AI_ENABLED, "1")]);
        assert!(!e.manual_mode);
        assert_eq!(e.effective_profile(), None);
    }

    #[test]
    fn manual_mode_honours_manual_profile() {
        let e = engine_from(&[
            (crate::property::PROP_AI_ENABLED, "0"),
            (crate::property::PROP_MANUAL_PROFILE, "3"),
        ]);
        assert!(e.manual_mode);
        assert_eq!(e.effective_profile(), Some(ProfileMode::Eco));
    }

    #[test]
    fn manual_profile_ignored_in_auto_mode() {
        let e = engine_from(&[
            (crate::property::PROP_AI_ENABLED, "1"),
            (crate::property::PROP_MANUAL_PROFILE, "3"),
        ]);
        assert_eq!(e.effective_profile(), None);
    }

    #[test]
    fn disable_tweak_blocks_everything() {
        let e = engine_from(&[
            (crate::property::PROP_AI_ENABLED, "0"),
            (crate::property::PROP_MANUAL_PROFILE, "1"),
            (crate::property::PROP_DISABLE_TWEAK, "1"),
        ]);
        assert_eq!(e.effective_profile(), None);
        assert!(!e.toggle_is_live(Toggle::LiteMode));
    }

    #[test]
    fn selection_updates_force_manual_profile() {
        let e = engine_from(&[
            (crate::property::PROP_AI_ENABLED, "0"),
            (crate::property::PROP_DISABLE_TWEAK, "1"),
        ]);
        let updates = e.selection_updates("1");
        assert!(updates.contains(&(crate::property::PROP_DISABLE_TWEAK.to_string(), "0".to_string())));
        assert!(updates.contains(&(crate::property::PROP_MANUAL_PROFILE.to_string(), "1".to_string())));
    }

    #[test]
    fn selection_updates_reject_unknown() {
        let e = ProfileEngine::default();
        assert!(e.selection_updates("9").is_empty());
    }
}
