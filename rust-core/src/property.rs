//! Typed view over the `persist.sys.azenithIntg.*` and
//! `persist.sys.azenithConfIntg.*` property namespaces the daemon reads.
//!
//! The daemon resolves every toggle through these names (see
//! `RomIntegratedAZenith/listproperties.md`), so the UI layer has to speak the
//! same names. Keeping them in one place stops the drift that produced the
//! dead toggles in the old app.

use serde::{Deserialize, Serialize};

pub const INTG_PREFIX: &str = "persist.sys.azenithIntg.";
pub const CONF_PREFIX: &str = "persist.sys.azenithConfIntg.";

/// Master switch read by `init.azenith.rc`: `1` starts the daemon on boot.
pub const PROP_STATE: &str = "persist.sys.azenithIntg.state";
pub const PROP_DISABLE_TWEAK: &str = "persist.sys.azenithIntg.disabletweak";
pub const PROP_DEBUG_MODE: &str = "persist.sys.azenithIntg.debugmode";
pub const PROP_AI_ENABLED: &str = "persist.sys.azenithConfIntg.AIenabled";
pub const PROP_MANUAL_PROFILE: &str = "persist.sys.azenithConfIntg.manual_profile";
pub const PROP_PROFILE_NOTIFICATIONS: &str = "persist.sys.azenithIntg.profilenotifications";
pub const PROP_SHOW_TOAST: &str = "persist.sys.azenithConfIntg.showtoast";
pub const PROP_FORCE_SIDEPANEL: &str = "persist.sys.azenithIntg.force_sidepanel";

/// Every toggle the daemon consumes, in one enum. `as_str()` gives the exact
/// property suffix; anything not listed here has no effect on the daemon and
/// must not get a switch in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Toggle {
    LiteMode,
    ClearBg,
    FreqOffset,
    Fstrim,
    Logd,
    WaltTunes,
    DThermal,
    Sfl,
    MaliSched,
    Fpsged,
    SchedTunes,
    JustInTime,
    DisableTrace,
    UseFpsgo,
    Renderer,
    SchemeConfig,
    Dnd,
    ThermalCore,
    AppPriority,
    GamePreload,
}

impl Toggle {
    pub const ALL: &'static [Toggle] = &[
        Toggle::LiteMode,
        Toggle::ClearBg,
        Toggle::FreqOffset,
        Toggle::Fstrim,
        Toggle::Logd,
        Toggle::WaltTunes,
        Toggle::DThermal,
        Toggle::Sfl,
        Toggle::MaliSched,
        Toggle::Fpsged,
        Toggle::SchedTunes,
        Toggle::JustInTime,
        Toggle::DisableTrace,
        Toggle::UseFpsgo,
        Toggle::Renderer,
        Toggle::SchemeConfig,
        Toggle::Dnd,
        Toggle::ThermalCore,
        Toggle::AppPriority,
        Toggle::GamePreload,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Toggle::LiteMode => "litemode",
            Toggle::ClearBg => "clearbg",
            Toggle::FreqOffset => "freqoffset",
            Toggle::Fstrim => "fstrim",
            Toggle::Logd => "logd",
            Toggle::WaltTunes => "walttunes",
            Toggle::DThermal => "DThermal",
            Toggle::Sfl => "SFL",
            Toggle::MaliSched => "malisched",
            Toggle::Fpsged => "fpsged",
            Toggle::SchedTunes => "schedtunes",
            Toggle::JustInTime => "justintime",
            Toggle::DisableTrace => "disabletrace",
            Toggle::UseFpsgo => "usefpsgo",
            Toggle::Renderer => "renderer",
            Toggle::SchemeConfig => "schemeconfig",
            Toggle::Dnd => "dnd",
            Toggle::ThermalCore => "thermalcore",
            Toggle::AppPriority => "iosched",
            Toggle::GamePreload => "APreload",
        }
    }

    pub fn full_key(self) -> String {
        format!("{}{}", CONF_PREFIX, self.as_str())
    }
}

/// The daemon treats `1`, `true`, `yes`, `on` as set; everything else is off.
pub fn is_truthy(raw: &str) -> bool {
    matches!(raw.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

/// Backend selection for `persist.sys.azenithConfIntg.renderer`.
/// The daemon does substring matching on unknown values, so unknown names
/// collapse to `Default` rather than being passed through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Renderer {
    Default,
    SkiaVulkan,
    SkiaVulkanThreaded,
    SkiaGles,
    SkiaGlesThreaded,
    OpenGL,
    OpenGLThreaded,
    Vulkan,
    Software,
}

impl Renderer {
    pub fn from_config(raw: &str) -> Renderer {
        match raw.trim().to_ascii_lowercase().as_str() {
            "skiavk" => Renderer::SkiaVulkan,
            "skiavkthreaded" => Renderer::SkiaVulkanThreaded,
            "skiagl" => Renderer::SkiaGles,
            "skiaglthreaded" => Renderer::SkiaGlesThreaded,
            "opengl" => Renderer::OpenGL,
            "openglthreaded" => Renderer::OpenGLThreaded,
            "vulkan" => Renderer::Vulkan,
            "software" => Renderer::Software,
            _ => Renderer::Default,
        }
    }

    pub fn as_config(self) -> &'static str {
        match self {
            Renderer::Default => "default",
            Renderer::SkiaVulkan => "skiavk",
            Renderer::SkiaVulkanThreaded => "skiavkthreaded",
            Renderer::SkiaGles => "skiagl",
            Renderer::SkiaGlesThreaded => "skiaglthreaded",
            Renderer::OpenGL => "opengl",
            Renderer::OpenGLThreaded => "openglthreaded",
            Renderer::Vulkan => "vulkan",
            Renderer::Software => "software",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truthy_matches_daemon() {
        assert!(is_truthy("1"));
        assert!(is_truthy(" true "));
        assert!(!is_truthy("0"));
        assert!(!is_truthy(""));
        assert!(!is_truthy("off"));
    }

    #[test]
    fn renderer_roundtrip() {
        for r in [
            Renderer::Default,
            Renderer::SkiaVulkan,
            Renderer::SkiaVulkanThreaded,
            Renderer::SkiaGles,
            Renderer::SkiaGlesThreaded,
            Renderer::OpenGL,
            Renderer::OpenGLThreaded,
            Renderer::Vulkan,
            Renderer::Software,
        ] {
            assert_eq!(Renderer::from_config(r.as_config()), r);
        }
    }

    #[test]
    fn toggle_keys_are_unique() {
        let mut keys: Vec<&str> = Toggle::ALL.iter().map(|t| t.as_str()).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n);
    }
}
