//! Brand values, the compressed application payload and the Windows
//! resources (icon, manifest, version info) of the installer.
//!
//! The payload is produced by `scripts/package-win.mjs` into
//! `installer/payload/payload.bin`; without it the installer still builds
//! (for development) and says so when run.

use std::path::PathBuf;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </asmv3:windowsSettings>
  </asmv3:application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = here.parent().unwrap().to_path_buf();

    let brand_file = root.join("brand.json");
    println!("cargo:rerun-if-changed={}", brand_file.display());
    let brand: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&brand_file).expect("brand.json is missing"))
            .expect("brand.json is not valid JSON");
    let get = |pointer: &str| brand.pointer(pointer).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let name = get("/name");
    let version = get("/version");
    let publisher = get("/publisher");
    let slug: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    let identifier = match get("/identifier") {
        id if !id.is_empty() => id,
        _ => format!("com.{slug}.app"),
    };
    for (key, value) in [
        ("BRAND_NAME", name.as_str()),
        ("BRAND_VERSION", version.as_str()),
        ("BRAND_PUBLISHER", publisher.as_str()),
        ("BRAND_IDENTIFIER", identifier.as_str()),
        ("BRAND_ACCENT", get("/accent").as_str()),
        ("BRAND_WEBSITE", get("/links/website").as_str()),
        ("BRAND_DESCRIPTION", get("/description").as_str()),
    ] {
        println!("cargo:rustc-env={key}={value}");
    }

    // The payload: built by the packaging script, optional for dev builds.
    let payload = std::env::var_os("CLICKER_PAYLOAD")
        .map(PathBuf::from)
        .unwrap_or_else(|| here.join("payload").join("payload.bin"));
    println!("cargo:rerun-if-env-changed=CLICKER_PAYLOAD");
    println!("cargo:rerun-if-changed={}", payload.display());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload.bin");
    match std::fs::read(&payload) {
        Ok(bytes) => std::fs::write(&out, bytes).unwrap(),
        Err(_) => {
            println!("cargo:warning=no payload at {} (development build)", payload.display());
            std::fs::write(&out, []).unwrap();
        }
    }
    println!("cargo:rerun-if-changed={}", root.join("assets").join("logo.svg").display());
    println!("cargo:rerun-if-changed=src/ui.html");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = root.join("src-tauri").join("icons").join("icon.ico");
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon_with_id(icon.to_str().unwrap(), "1");
        res.set_manifest(MANIFEST);
        res.set("ProductName", &name);
        res.set("FileDescription", &format!("{name} Setup"));
        res.set("CompanyName", &publisher);
        res.set("LegalCopyright", &format!("MIT License, {publisher}"));
        res.set("ProductVersion", &version);
        res.set("FileVersion", &version);
        res.set("OriginalFilename", &format!("{name}-setup.exe"));
        let mut packed = 0u64;
        for (i, part) in version.split('.').take(3).enumerate() {
            packed |= part.parse::<u64>().unwrap_or(0) << (48 - 16 * i);
        }
        res.set_version_info(tauri_winres::VersionInfo::FILEVERSION, packed);
        res.set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, packed);
        res.compile().expect("cannot embed the installer resources");
    }
}
