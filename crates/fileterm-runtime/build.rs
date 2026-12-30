fn main() {
    let portable_build = std::env::var("FILETERM_PORTABLE_BUILD").as_deref() == Ok("1");
    println!("cargo:rerun-if-env-changed=FILETERM_PORTABLE_BUILD");
    println!(
        "cargo:rustc-env=FILETERM_PORTABLE_BUILD={}",
        if portable_build { "1" } else { "0" }
    );

    if cfg!(feature = "desktop")
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/tauri/src-tauri/windows-app-manifest.xml");
        println!("cargo:rerun-if-changed={}", manifest.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
}
