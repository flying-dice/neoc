//! Writes the declarations of every module: `cargo run -p neoc-vm --example declarations -- <dir>`
//! (`schema.json`, `types.d.ts`, and the luau-lsp type definitions under `types/`, one file per module; with no
//! directory, the schema on stdout).

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let schema = serde_json::to_string_pretty(&neoc_vm::declarations::schema())?;
    let Some(dir) = std::env::args().nth(1).map(PathBuf::from) else {
        println!("{schema}");
        return Ok(());
    };
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("schema.json"), schema + "\n")?;
    std::fs::write(dir.join("types.d.ts"), neoc_vm::declarations::typescript())?;
    for (path, text) in neoc_vm::types::tree() {
        let file = dir.join("types").join(path);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, text)?;
    }
    Ok(())
}
