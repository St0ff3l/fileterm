use std::{env, fs, path::Path};

fn main() -> std::io::Result<()> {
    let out = env::var_os("OUT_DIR").unwrap();
    let out = Path::new(&out);
    let stylesheet = "../../assets/styles/text-fonts.css";
    println!("cargo:rerun-if-changed={stylesheet}");
    let css = fs::read_to_string(stylesheet)?;
    let mut fonts = String::from("vec![\n");
    let mut count = 0;
    for src in css.split("url(").skip(1) {
        let path = src
            .split_once(')')
            .expect("font URL")
            .0
            .trim()
            .trim_matches(['\'', '"']);
        let file = path
            .strip_prefix("../ui/fonts/text/")
            .expect("local FileTerm font");
        assert!(
            file.ends_with(".ttf") && !file.contains(".."),
            "invalid font {file}"
        );
        let path = format!("/../../assets/ui/fonts/text/{file}");
        println!("cargo:rerun-if-changed=.{path}");
        fonts.push_str(&format!(
            r#"Cow::Borrowed(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), {path:?}))),"#
        ));
        count += 1;
    }
    assert!(
        count > 0 && count == css.matches("@font-face").count(),
        "expected one offline font per face"
    );
    fonts.push(']');
    fs::write(out.join("fonts.rs"), fonts)?;

    let dir = Path::new("../../assets/ui/icons");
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
            let raw = raw.replace("var(--app-icon-scaled-stroke-width, 28.8)", "28.8");
            let stroke = [
                "var(--app-icon-stroke-width, 1.5)",
                "var(--app-icon-stroke-width, 1.6)",
            ]
            .into_iter()
            .find(|value| raw.contains(value))
            .unwrap_or("var(--app-icon-stroke-width, 1.8)");
            if name == "app-close" {
                let tab = raw.replace(stroke, "1.8");
                icons.push_str(&format!("\"tab-app-close\" => {tab:?},\n"));
                let close = raw.replace(stroke, "2.4");
                icons.push_str(&format!("\"window-app-close\" => {close:?},\n"));
            }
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
                _ if stroke.ends_with("1.6)") => "1.6",
                _ if stroke.ends_with("1.5)") => "1.5",
                _ => "1.8",
            };
            let svg = raw.replace(stroke, width);
            icons.push_str(&format!("{name:?} => {svg:?},\n"));
        }
    }
    icons.push_str("_ => panic!(\"Unknown FileTerm icon: {name}\"),\n}");
    assert!(
        !icons.contains("var(--app-icon-stroke-width"),
        "unresolved SVG stroke width"
    );
    fs::write(out.join("icons.rs"), icons)?;
    completion_specs(out)?;
    file_icons(out)
}

// Use the same offline SVGs as the renderer, including its monochrome path data.
fn file_icons(out: &Path) -> std::io::Result<()> {
    let root = Path::new("../../assets/ui/file-icons");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut cases = String::from("match key {\n");
    for group in ["file", "folder"] {
        for entry in fs::read_dir(root.join("jetbrains").join(group))? {
            let path = entry?.path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let name = path.file_name().unwrap().to_str().unwrap();
            let svg = fs::read_to_string(&path)?;
            cases.push_str(&format!("\"{group}/{name}\" => cached_svg!({svg:?}),\n"));
        }
    }
    cases.push_str("_ => return None,\n}");
    fs::write(out.join("jetbrains_icons.rs"), cases)?;
    let mut cases = String::from("match key {\n");
    let source = fs::read_to_string(root.join("openai.ts"))?;
    for block in source.split("\n  }").filter(|part| part.contains(": {")) {
        let name = block
            .split_once(": {")
            .unwrap()
            .0
            .lines()
            .last()
            .unwrap()
            .trim();
        let field = |key: &str| block.split_once(key).unwrap().1.split_once('\'').unwrap().0;
        let view = field("viewBox: '");
        let path = field("d: '");
        let rule = if block.contains("fillRule: 'evenodd'") {
            "evenodd"
        } else {
            "nonzero"
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}"><path fill-rule="{rule}" d="{path}"/></svg>"#
        );
        cases.push_str(&format!("{name:?} => {svg:?},\n"));
    }
    cases.push_str("_ => return None,\n}");
    fs::write(out.join("file_icons.rs"), cases)
}

// Reuse the audited offline Fig data. No CLI generators run at build or lookup time.
fn completion_specs(out: &Path) -> std::io::Result<()> {
    use serde_json::{Value, json};
    use std::io::Write;
    let root = Path::new("../tauri/src/renderer/features/terminal/autocomplete/specs");
    println!("cargo:rerun-if-changed={}", root.display());
    if !root.join("index.json").try_exists()? {
        println!(
            "cargo:warning=Fig specs missing. Run node ../tauri/scripts/sync-completion-specs.mjs for SSH command suggestions."
        );
        fs::write(out.join("fig.data"), [])?;
        return fs::write(out.join("fig-index.json"), "{}");
    }
    let manifest: Value = serde_json::from_slice(&fs::read(root.join("index.json"))?)?;
    let mut index = json!({});
    let mut pack = std::io::BufWriter::new(fs::File::create(out.join("fig.data"))?);
    let mut offset = 0;
    for (name, entry) in manifest["commands"].as_object().expect("Fig commands") {
        let file = entry["file"].as_str().expect("Fig filename");
        assert!(file.ends_with(".json") && !file.contains(['/', '\\']));
        let mut compressed =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        compressed.write_all(&fs::read(root.join(file))?)?;
        let bytes = compressed.finish()?;
        let end = offset + bytes.len();
        index[name] = json!([offset, end, entry["description"]]);
        pack.write_all(&bytes)?;
        offset = end;
    }
    pack.flush()?;
    fs::write(out.join("fig-index.json"), serde_json::to_vec(&index)?)
}
