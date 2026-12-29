//! JNI bridge: exposes the Rust core to the Kotlin UI layer.
//!
//! The old app kept a second copy of this logic in Kotlin and the two drifted;
//! this bridge is the only implementation. Kotlin calls these functions, the
//! Rust core does the work, and the UI renders the result.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring};
use jni::JNIEnv;

use azenith_gamespace_core::game::GameRegistry;
use azenith_gamespace_core::profile::ProfileEngine;
use azenith_gamespace_core::selinux::Policy;

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativevalidatePackage(
    mut env: JNIEnv,
    _class: JClass,
    pkg: JString,
) -> jboolean {
    let pkg: String = match env.get_string(&pkg) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    GameRegistry::is_valid_package(&pkg) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativegamesToJson(
    mut env: JNIEnv,
    _class: JClass,
    packages: JString,
) -> jstring {
    let raw: String = match env.get_string(&packages) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let list: Vec<String> = raw
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect();
    let reg = GameRegistry::from_list(list);
    env.new_string(reg.to_json())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativegamesFromJson(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jstring {
    let raw: String = match env.get_string(&json) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let text = match GameRegistry::from_json(&raw) {
        Ok(reg) => reg.packages().collect::<Vec<_>>().join("\n"),
        Err(_) => String::new(),
    };
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativeparseDaemonState(
    mut env: JNIEnv,
    _class: JClass,
    raw: JString,
) -> jstring {
    let raw: String = match env.get_string(&raw) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let st = azenith_gamespace_core::daemon::DaemonState::parse(&raw);
    let json = serde_json::json!({
        "profile": st.profile,
        "activeApp": st.active_app,
        "screen": st.screen,
        "batterySaver": st.battery_saver,
        "zenMode": st.zen_mode,
        "batteryLevel": st.battery_level,
        "charging": st.charging,
    });
    env.new_string(json.to_string())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativeselinuxPolicy(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let policy = Policy::default().render();
    env.new_string(policy)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativeisTruthy(
    mut env: JNIEnv,
    _class: JClass,
    raw: JString,
) -> jboolean {
    let raw: String = match env.get_string(&raw) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    azenith_gamespace_core::property::is_truthy(&raw) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_zx_azenith_core_CoreBridge_nativeprofileFromProps(
    mut env: JNIEnv,
    _class: JClass,
    disable_tweak: jboolean,
    ai_enabled: jboolean,
    manual_profile: JString,
) -> jstring {
    let manual: String = match env.get_string(&manual_profile) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let engine = ProfileEngine {
        disable_tweak: disable_tweak != 0,
        manual_mode: ai_enabled == 0,
        manual_profile: azenith_gamespace_core::profile::ProfileMode::from_id(&manual),
    };
    let json = serde_json::json!({
        "disableTweak": engine.disable_tweak,
        "manualMode": engine.manual_mode,
        "manualProfile": engine.manual_profile.map(|m| m.id()),
        "effectiveProfile": engine.effective_profile().map(|m| m.id()),
    });
    env.new_string(json.to_string())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
