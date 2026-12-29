//! AZenithGameSpace Rust core.
//!
//! This crate is the Rust replacement for the Kotlin/Java control logic that
//! used to live inside the manager app: the daemon client model, the game
//! registry, the profile engine, and the SELinux policy model. The Android UI
//! layer (Compose) stays a thin shell that calls into these types through a
//! JNI bridge or the binder interface, because Compose UI cannot itself be
//! compiled to Rust.

pub mod daemon;
pub mod game;
pub mod profile;
pub mod property;
pub mod selinux;
pub mod service;

pub use daemon::{DaemonState, ReconnectPolicy, TaskName, Transaction, SERVICE_NAME, INTERFACE_VERSION};
pub use game::{GameConfig, GameRegistry};
pub use profile::{ProfileEngine, ProfileMode};
pub use selinux::Policy;
