//! The product this installer carries, from brand.json via build.rs.

pub const NAME: &str = env!("BRAND_NAME");
pub const VERSION: &str = env!("BRAND_VERSION");
pub const PUBLISHER: &str = env!("BRAND_PUBLISHER");
pub const IDENTIFIER: &str = env!("BRAND_IDENTIFIER");
pub const ACCENT: &str = env!("BRAND_ACCENT");
pub const WEBSITE: &str = env!("BRAND_WEBSITE");
pub const DESCRIPTION: &str = env!("BRAND_DESCRIPTION");

pub fn exe_name() -> String {
    format!("{NAME}.exe")
}

pub fn shortcut_name() -> String {
    format!("{NAME}.lnk")
}

/// `1.2.10` > `1.2.9`; anything unparsable counts as 0.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| -> Vec<u64> {
        v.trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
    };
    let (mut a, mut b) = (parts(a), parts(b));
    a.resize(3, 0);
    b.resize(3, 0);
    a.cmp(&b)
}

#[cfg(test)]
mod tests {
    use super::compare_versions;
    use std::cmp::Ordering::*;

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(compare_versions("1.2.10", "1.2.9"), Greater);
        assert_eq!(compare_versions("1.0", "1.0.0"), Equal);
        assert_eq!(compare_versions("v2.0.0", "10.0.0"), Less);
        assert_eq!(compare_versions("1.0.0-beta", "1.0.0"), Equal);
    }
}
