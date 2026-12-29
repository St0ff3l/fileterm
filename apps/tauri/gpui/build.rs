use std::{env, fs, path::Path};

fn main() -> std::io::Result<()> {
    let dir = Path::new("../src/renderer/assets/icons");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut icons = String::from("match name {\n");
    for entry in fs::read_dir(dir)? {
        let group = entry?.path();
        if !group.is_dir() {
            continue;
        }
        for file in fs::read_dir(group)? {
            let path = file?.path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let name = path.file_stem().unwrap().to_str().unwrap();
            // Native SVG rasterizers do not resolve the renderer's CSS variables.
            let raw = fs::read_to_string(&path)?;
            let stroke = "var(--app-icon-stroke-width, 1.8)";
            if name.starts_with("app-") {
                let thin = raw.replace(stroke, "1.35");
                icons.push_str(&format!("\"manager-{name}\" => {thin:?},\n"));
            }
            if matches!(
                name,
                "app-shield" | "app-terminal" | "app-grid" | "app-rdp" | "app-vnc"
            ) {
                let protocol = raw.replace(stroke, "1.3");
                icons.push_str(&format!("\"protocol-{name}\" => {protocol:?},\n"));
            }
            let width = match name {
                "app-shield" | "app-history" | "app-transfer" => "1.4",
                "app-window-restore"
                | "app-window-maximize"
                | "app-window-minimize"
                | "app-close" => "1.5",
                _ => "1.8",
            };
            let svg = raw.replace(stroke, width);
            icons.push_str(&format!("{name:?} => {svg:?},\n"));
        }
    }
    icons.push_str("_ => panic!(\"Unknown FileTerm icon: {name}\"),\n}");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("icons.rs"),
        icons,
    )
}
