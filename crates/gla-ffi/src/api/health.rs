//! Minimal health-check command exposed across the `flutter_rust_bridge`
//! boundary. It is the first domain DTO to cross the bridge and exists only to
//! prove the Dart -> Rust wiring end to end for Phase 0.

/// Typed result of the Rust-side health check.
pub struct HealthReport {
    /// Whether the Rust core considers itself operational.
    pub healthy: bool,
    /// Human-readable status message rendered by the Flutter shell.
    pub message: String,
    /// Version of the `gla-ffi` crate that produced this report.
    pub ffi_crate_version: String,
}

/// Initializes the Rust core. The generated `RustLib.init()` invokes this once
/// before any other bridge call.
#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
    if let Ok(paths) = gla_application::AppPaths::current() {
        crate::api::backup::recover_interrupted_restore(&paths);
        crate::api::backup::cleanup_stale_backup_temps(&paths);
        crate::api::collection::reconcile_media_on_startup(&paths);
    }
}

/// Reports the health of the Rust core across the FFI bridge.
pub fn health_check() -> HealthReport {
    HealthReport {
        healthy: true,
        message: "gla-ffi bridge is healthy".to_owned(),
        ffi_crate_version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_check_reports_healthy_core_with_crate_version() {
        let report = health_check();
        assert!(report.healthy, "core should report healthy");
        assert_eq!(report.ffi_crate_version, env!("CARGO_PKG_VERSION"));
        assert!(
            report.message.contains("healthy"),
            "message should describe a healthy bridge, got: {:?}",
            report.message
        );
    }
}
