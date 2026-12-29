//! Game registry: the list of managed games plus per-game overrides.
//!
//! Mirrors `gamelist.txt` + `game_configs.json` as the daemon stores them, and
//! the per-game config schema of `IAZenithService` v4+.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Per-game configuration. Field names are the daemon's JSON keys and must not
/// be renamed: `game_configs.json` is a wire format shared with the daemon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    pub perf_lite_mode: String,
    pub dnd_on_gaming: String,
    pub app_priority: String,
    pub game_preload: String,
    pub refresh_rate: String,
    pub renderer: String,
    pub resolution_downscale: String,
    pub resolution_fps: String,
    pub bypass_charging: String,
}

impl Default for GameConfig {
    fn default() -> Self {
        GameConfig {
            perf_lite_mode: "default".into(),
            dnd_on_gaming: "default".into(),
            app_priority: "default".into(),
            game_preload: "default".into(),
            refresh_rate: "default".into(),
            renderer: "default".into(),
            resolution_downscale: "default".into(),
            resolution_fps: "60".into(),
            bypass_charging: "default".into(),
        }
    }
}

impl GameConfig {
    /// A tri-state value: `default` inherits the global toggle, otherwise it is
    /// an explicit on/off from the per-app screen.
    pub fn is_modified(&self) -> bool {
        self != &GameConfig::default()
    }

    /// Effective refresh rate in Hz, or `None` when inheriting.
    /// The daemon only accepts whole numbers.
    pub fn effective_refresh_rate(&self) -> Option<u32> {
        let raw = self.refresh_rate.trim().trim_end_matches("Hz").trim_end_matches("hz").trim();
        if raw.is_empty() || raw == "default" || !raw.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        raw.parse().ok()
    }

    /// Effective downscale factor (1.0 = none), or `None` when inheriting.
    pub fn effective_downscale(&self) -> Option<f32> {
        let raw = self.resolution_downscale.trim();
        if raw.is_empty() || raw == "default" {
            return None;
        }
        raw.parse().ok().filter(|v| *v > 0.0)
    }

    fn tri(&self, raw: &str) -> Option<bool> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" | "" => None,
            v => Some(crate::property::is_truthy(v)),
        }
    }

    pub fn lite_mode(&self) -> Option<bool> {
        self.tri(&self.perf_lite_mode)
    }

    pub fn dnd_on_gaming(&self) -> Option<bool> {
        self.tri(&self.dnd_on_gaming)
    }

    pub fn app_priority(&self) -> Option<bool> {
        self.tri(&self.app_priority)
    }

    pub fn game_preload(&self) -> Option<bool> {
        self.tri(&self.game_preload)
    }

    pub fn bypass_charging(&self) -> Option<bool> {
        self.tri(&self.bypass_charging)
    }

    pub fn renderer(&self) -> Option<crate::property::Renderer> {
        match self.renderer.trim().to_ascii_lowercase().as_str() {
            "default" | "" => None,
            _ => Some(crate::property::Renderer::from_config(&self.renderer)),
        }
    }
}

/// The set of games the daemon manages, keyed by package name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRegistry {
    games: BTreeMap<String, GameConfig>,
}

impl GameRegistry {
    pub fn new() -> Self {
        GameRegistry::default()
    }

    pub fn from_list(packages: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut reg = GameRegistry::new();
        for pkg in packages {
            reg.add(pkg.as_ref());
        }
        reg
    }

    pub fn from_json(raw: &str) -> Result<GameRegistry, serde_json::Error> {
        let games = serde_json::from_str::<BTreeMap<String, GameConfig>>(raw)?;
        Ok(GameRegistry { games })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.games).unwrap_or_else(|_| "{}".into())
    }

    /// The daemon only accepts real package names: at least 3 chars, one dot,
    /// no whitespace. The same check lives in `daemon/applist.rs`.
    pub fn is_valid_package(pkg: &str) -> bool {
        let pkg = pkg.trim();
        if pkg.len() < 3 || pkg.len() > 255 || !pkg.contains('.') {
            return false;
        }
        pkg.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'$')
            && !pkg.starts_with('.')
            && !pkg.ends_with('.')
    }

    pub fn add(&mut self, pkg: &str) -> bool {
        let pkg = pkg.trim();
        if !Self::is_valid_package(pkg) {
            return false;
        }
        self.games.entry(pkg.to_string()).or_default();
        true
    }

    pub fn remove(&mut self, pkg: &str) -> bool {
        let pkg = pkg.trim();
        if !Self::is_valid_package(pkg) {
            return false;
        }
        self.games.remove(pkg).is_some()
    }

    pub fn contains(&self, pkg: &str) -> bool {
        self.games.contains_key(pkg.trim())
    }

    pub fn get(&self, pkg: &str) -> Option<&GameConfig> {
        self.games.get(pkg.trim())
    }

    pub fn get_mut(&mut self, pkg: &str) -> Option<&mut GameConfig> {
        self.games.get_mut(pkg.trim())
    }

    pub fn set_config(&mut self, pkg: &str, config: GameConfig) -> bool {
        let pkg = pkg.trim();
        if !Self::is_valid_package(pkg) {
            return false;
        }
        self.games.insert(pkg.to_string(), config);
        true
    }

    pub fn remove_config(&mut self, pkg: &str) -> bool {
        self.remove(pkg)
    }

    pub fn packages(&self) -> impl Iterator<Item = &str> {
        self.games.keys().map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    /// Packages that no longer exist on the device. The app shows these as
    /// "stale" entries; removing them is one call.
    pub fn stale_packages(&self, installed: &std::collections::HashSet<String>) -> Vec<String> {
        self.games
            .keys()
            .filter(|pkg| !installed.contains(*pkg))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_validation_matches_daemon() {
        assert!(GameRegistry::is_valid_package("com.example.game"));
        assert!(GameRegistry::is_valid_package("org.foo.bar_1"));
        assert!(!GameRegistry::is_valid_package("ab"));
        assert!(!GameRegistry::is_valid_package("nodot"));
        assert!(!GameRegistry::is_valid_package(".leading.dot"));
        assert!(!GameRegistry::is_valid_package("trailing."));
        assert!(!GameRegistry::is_valid_package("has space.game"));
    }

    #[test]
    fn add_remove_roundtrip() {
        let mut reg = GameRegistry::new();
        assert!(reg.add("com.example.game"));
        assert!(reg.contains("com.example.game "));
        assert!(reg.remove(" com.example.game"));
        assert!(!reg.contains("com.example.game"));
        assert!(!reg.remove("com.example.game"));
    }

    #[test]
    fn json_roundtrip() {
        let mut reg = GameRegistry::new();
        reg.add("com.example.game");
        reg.get_mut("com.example.game").unwrap().refresh_rate = "120".into();
        let json = reg.to_json();
        let back = GameRegistry::from_json(&json).unwrap();
        assert_eq!(reg, back);
        assert_eq!(
            back.get("com.example.game").unwrap().effective_refresh_rate(),
            Some(120)
        );
    }

    #[test]
    fn tri_state_defaults() {
        let cfg = GameConfig::default();
        assert_eq!(cfg.lite_mode(), None);
        assert_eq!(cfg.dnd_on_gaming(), None);
        assert_eq!(cfg.effective_refresh_rate(), None);
        assert_eq!(cfg.effective_downscale(), None);
        let on = GameConfig { perf_lite_mode: "1".into(), ..Default::default() };
        assert_eq!(on.lite_mode(), Some(true));
        let off = GameConfig { dnd_on_gaming: "0".into(), ..Default::default() };
        assert_eq!(off.dnd_on_gaming(), Some(false));
    }

    #[test]
    fn stale_detection() {
        let mut reg = GameRegistry::new();
        reg.add("com.example.game");
        reg.add("com.example.gone");
        let installed: std::collections::HashSet<String> =
            ["com.example.game".to_string()].into_iter().collect();
        assert_eq!(reg.stale_packages(&installed), vec!["com.example.gone".to_string()]);
    }
}
