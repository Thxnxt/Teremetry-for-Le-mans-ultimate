fn main() {
    // A direct portable build must re-embed assets after a frontend-only change.
    if std::path::Path::new("../dist").exists() {
        println!("cargo:rerun-if-changed=../dist");
    }
    tauri_build::build()
}
