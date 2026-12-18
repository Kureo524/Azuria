// Le design system est généré depuis la source unique `shared/DESIGN_TOKENS.json` : un global Slint `Ds`.
use std::{env, fs, path::PathBuf};

fn flatten(prefix: &str, v: &serde_json::Value, out: &mut Vec<String>) {
    let name = prefix.to_lowercase().replace('_', "-");
    match v {
        serde_json::Value::Object(map) => {
            for (k, child) in map {
                let k = k.chars().fold(String::new(), |mut s, c| {
                    if c.is_uppercase() {
                        s.push('-');
                    }
                    s.push(c.to_ascii_lowercase());
                    s
                });
                let p = if prefix.is_empty() { k } else { format!("{prefix}-{k}") };
                flatten(&p, child, out);
            }
        }
        serde_json::Value::String(s) if s.starts_with('#') => {
            out.push(format!("    out property <color> {name}: {s};"));
        }
        serde_json::Value::Number(n) => {
            let x = n.as_f64().unwrap();
            let line = if name.starts_with("motion-ms") {
                format!("    out property <duration> {}: {}ms;", name.replace("motion-ms", "motion"), x)
            } else if name.contains("opacity") || name.contains("target") || name.contains("factor") || name.contains("weight") || name == "schema-version" {
                format!("    out property <float> {name}: {x};")
            } else {
                format!("    out property <length> {name}: {x}px;")
            };
            out.push(line);
        }
        _ => {}
    }
}

fn main() {
    let tokens = PathBuf::from("../shared/DESIGN_TOKENS.json");
    println!("cargo:rerun-if-changed={}", tokens.display());
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(&tokens).unwrap()).unwrap();
    let mut lines = vec!["// Généré par build.rs depuis shared/DESIGN_TOKENS.json : ne pas modifier.".to_string(), "export global Ds {".to_string()];
    flatten("", &json, &mut lines);
    lines.push("}".into());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("tokens.slint"), lines.join("\n")).unwrap();
    let config = slint_build::CompilerConfiguration::new().with_include_paths(vec![out]);
    slint_build::compile_with_config("ui/scene.slint", config).unwrap();
}
