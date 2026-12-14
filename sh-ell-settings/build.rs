use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/themes");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let themes_dir = PathBuf::from("assets/themes");
    let mut entries = Vec::new();
    if let Ok(rd) = fs::read_dir(&themes_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(content) = fs::read_to_string(&p) {
                    if !content.trim().is_empty() {
                        entries.push((p.file_name().unwrap().to_string_lossy().to_string(), content));
                    }
                }
            }
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut code = String::from("pub static BUNDLED_THEMES: &[&str] = &[\n");
    for (_, content) in &entries {
        code.push_str(&format!("    {:?},\n", content));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("bundled_themes.rs"), code).unwrap();
}
