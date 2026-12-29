//! Renders the SELinux policy the Rust core models into the CIL file the ROM
//! tree ships. Run with: cargo run --example render_policy
//!
//! stdout = the policy, stderr = the file_contexts entry.

fn main() {
    let policy = azenith_gamespace_core::Policy::default();
    print!("{}", policy.render());
    eprint!("{}", policy.file_context());
}
