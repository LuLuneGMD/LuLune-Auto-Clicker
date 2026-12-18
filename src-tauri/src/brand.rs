//! The app's identity, read from brand.json by build.rs. Change the name there.

pub const NAME: &str = env!("BRAND_NAME");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PUBLISHER: &str = env!("BRAND_PUBLISHER");
pub const ACCENT: &str = env!("BRAND_ACCENT");
pub const WEBSITE: &str = env!("BRAND_WEBSITE");
pub const REPOSITORY: &str = env!("BRAND_REPOSITORY");
/// True when brand.json carries an update endpoint and its public key.
pub const UPDATER: bool = !env!("BRAND_UPDATER").is_empty();
