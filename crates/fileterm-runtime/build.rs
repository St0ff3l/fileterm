fn main() {
    let portable_build = std::env::var("FILETERM_PORTABLE_BUILD").as_deref() == Ok("1");
    println!("cargo:rerun-if-env-changed=FILETERM_PORTABLE_BUILD");
    println!(
        "cargo:rustc-env=FILETERM_PORTABLE_BUILD={}",
        if portable_build { "1" } else { "0" }
    );
}
