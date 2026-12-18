//! The web interface tests run against the settings Rust produces by default.
//! This keeps `src/test/default-settings.json` in step: set UPDATE_FIXTURES=1
//! to rewrite it after changing a default.

use clicker_core::settings::Settings;
use std::path::PathBuf;

#[test]
fn default_settings_fixture_is_current() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/test/default-settings.json");
    let mut current = serde_json::to_string_pretty(&Settings::default()).unwrap();
    current.push('\n');
    if std::env::var_os("UPDATE_FIXTURES").is_some() || !path.exists() {
        std::fs::write(&path, &current).unwrap();
        return;
    }
    let stored = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    assert_eq!(stored, current, "defaults changed: run with UPDATE_FIXTURES=1");
}
