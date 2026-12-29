//! SELinux policy model for the GameSpace package and its daemon.
//!
//! The old tree shipped no policy for the app side at all: the manager relies
//! on `sharedUserId="android.uid.system"` and a platform signature, which
//! works only on ROMs that sign the app with the platform key. This module
//! generates the policy statements a ROM tree needs so the app and the daemon
//! can talk without `permissive` or `su`.

use std::fmt::Write;

/// The app's Linux identity. `sharedUserId="android.uid.system"` puts the app
/// in the `platform` domain, which already has the binder and settings access
/// it needs; the daemon runs in its own `azenith_service` domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppDomain {
    /// Signed with the platform key, `sharedUserId="android.uid.system"`.
    Platform,
    /// Signed with its own key: a normal `priv_app`.
    PrivApp,
}

/// What the policy has to cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub app_domain: AppDomain,
    /// The daemon service name registered with servicemanager.
    pub service_name: &'static str,
    /// SELinux type of the daemon binary.
    pub daemon_type: &'static str,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            app_domain: AppDomain::Platform,
            service_name: crate::daemon::SERVICE_NAME,
            daemon_type: "azenith_service",
        }
    }
}

impl Policy {
    /// The service-manager label the daemon registers under. Vendor HAL-style
    /// names land in the `default_android_service` label on modern Android.
    pub fn service_label(&self) -> &'static str {
        "default_android_service"
    }

    /// CIL rules the ROM tree must include for the app side. These mirror the
    /// shipped `azenith_sepolicy.cil` plus the app-to-daemon binder calls that
    /// policy was missing: without them every `checkService` from the app is
    /// denied and the UI shows "daemon unavailable" even when it runs.
    pub fn app_rules(&self) -> String {
        let mut out = String::new();
        let app = match self.app_domain {
            AppDomain::Platform => "platform_app",
            AppDomain::PrivApp => "priv_app",
        };
        let daemon = self.daemon_type;
        let _ = writeln!(out, ";; AZenithGameSpace app <-> daemon binder access");
        let _ = writeln!(out, "(allow {app} {daemon} (binder (call transfer)))");
        let _ = writeln!(out, "(allow {daemon} {app} (binder (transfer)))");
        let _ = writeln!(out, "(allow {app} {label} (service_manager (find)))", label = self.service_label());
        out
    }

    /// The daemon-side rules, matching `azenith_sepolicy.cil` in the ROM repo
    /// minus the ones the platform already grants. Kept here so the app tree
    /// ships one self-contained policy file instead of pointing at a wiki.
    pub fn daemon_rules(&self) -> String {
        let daemon = self.daemon_type;
        let mut out = String::new();
        let _ = writeln!(out, ";; AZenith daemon: properties, binder, sysfs tuning");
        let _ = writeln!(out, "(allow {daemon} system_prop (file (getattr map open read)))");
        let _ = writeln!(out, "(allow {daemon} system_prop (property_service (set)))");
        let _ = writeln!(out, "(allow {daemon} servicemanager (binder (call transfer)))");
        let _ = writeln!(out, "(allow {daemon} system_server (binder (call transfer)))");
        let _ = writeln!(out, "(allow system_server {daemon} (binder (call transfer)))");
        for svc in [
            "window_service",
            "power_service",
            "activity_service",
            "display_service",
            "notification_service",
            "settings_service",
            "battery_service",
            "package_service",
            "permission_service",
        ] {
            let _ = writeln!(out, "(allow {daemon} {svc} (service_manager (find)))");
        }
        let _ = writeln!(out, "(allow {daemon} proc (dir (search)))");
        let _ = writeln!(out, "(allow {daemon} proc (file (getattr open read write)))");
        let _ = writeln!(out, "(allow {daemon} proc_sched (file (getattr open read setattr write)))");
        let _ = writeln!(out, "(allow {daemon} sysfs (dir (search)))");
        let _ = writeln!(out, "(allow {daemon} sysfs (file (getattr open read setattr write)))");
        let _ = writeln!(out, "(allow {daemon} sysfs_devices_system_cpu (file (setattr write)))");
        out
    }

    /// The complete policy file the ROM tree should ship.
    pub fn render(&self) -> String {
        let mut out = String::new();
        let daemon = self.daemon_type;
        let _ = writeln!(out, ";; AZenithGameSpace SELinux policy (generated, do not edit by hand)");
        let _ = writeln!(out, "(type {daemon})");
        let _ = writeln!(out, "(roletype object_r {daemon})");
        let _ = writeln!(out, "(type {daemon}_exec)");
        let _ = writeln!(out, "(roletype object_r {daemon}_exec)");
        let _ = writeln!(out, "(typeattributeset domain ({daemon}))");
        let _ = writeln!(out, "(typeattributeset mlstrustedsubject ({daemon}))");
        let _ = writeln!(out, "(allow init {daemon}_exec (file (execute getattr open read)))");
        let _ = writeln!(out, "(allow init {daemon} (process (noatsecure rlimitinh siginh transition)))");
        let _ = writeln!(out, "(allow {daemon} {daemon} (capability (chown dac_override dac_read_search fowner kill setgid setuid sys_admin sys_nice sys_ptrace)))");
        let _ = writeln!(out, "(allow {daemon} vendor_shell_exec (file (execute execute_no_trans getattr map open read)))");
        let _ = writeln!(out, "(allow {daemon} vendor_toolbox_exec (file (execute execute_no_trans getattr map open read)))");
        let _ = writeln!(out, "(allow {daemon} system_file (file (execute execute_no_trans getattr map open read)))");
        out.push('\n');
        out.push_str(&self.daemon_rules());
        out.push('\n');
        out.push_str(&self.app_rules());
        out
    }

    /// `file_contexts` entry for the daemon binary.
    pub fn file_context(&self) -> String {
        format!("/vendor/bin/hw/{}[^\u{0}]* u:object_r:{}_exec:s0\n", "azenith-service", self.daemon_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_cover_app_to_daemon_call() {
        let p = Policy::default();
        let rules = p.app_rules();
        assert!(rules.contains("(allow platform_app azenith_service (binder (call transfer)))"));
        assert!(rules.contains("default_android_service"));
    }

    #[test]
    fn priv_app_variant_switches_label() {
        let p = Policy { app_domain: AppDomain::PrivApp, ..Policy::default() };
        assert!(p.app_rules().contains("(allow priv_app azenith_service"));
        assert!(!p.app_rules().contains("platform_app"));
    }

    #[test]
    fn rendered_file_has_all_sections() {
        let rendered = Policy::default().render();
        assert!(rendered.contains("(type azenith_service)"));
        assert!(rendered.contains("system_prop"));
        assert!(rendered.contains("service_manager (find)"));
        assert!(rendered.contains("sysfs_devices_system_cpu"));
    }

    #[test]
    fn file_context_names_the_binary() {
        let fc = Policy::default().file_context();
        assert!(fc.starts_with("/vendor/bin/hw/azenith-service"));
        assert!(fc.contains("azenith_service_exec"));
    }
}
