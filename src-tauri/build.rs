//! Exposes brand.json (the single source of the app's name) to the Rust code
//! as compile-time environment variables.

fn main() {
    let path = "../brand.json";
    println!("cargo:rerun-if-changed={path}");
    let text = std::fs::read_to_string(path).expect("brand.json is missing");
    let brand: serde_json::Value = serde_json::from_str(&text).expect("brand.json is not valid JSON");
    let get = |pointer: &str| brand.pointer(pointer).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let name = get("/name");
    assert!(!name.is_empty(), "brand.json: name is empty");
    println!("cargo:rustc-env=BRAND_NAME={name}");
    println!("cargo:rustc-env=BRAND_PUBLISHER={}", get("/publisher"));
    println!("cargo:rustc-env=BRAND_ACCENT={}", get("/accent"));
    println!("cargo:rustc-env=BRAND_WEBSITE={}", get("/links/website"));
    println!("cargo:rustc-env=BRAND_REPOSITORY={}", get("/links/repository"));
    let updater = !get("/updater/endpoint").is_empty() && !get("/updater/pubkey").is_empty();
    println!("cargo:rustc-env=BRAND_UPDATER={}", if updater { "1" } else { "" });
    tauri_build::build();
}
