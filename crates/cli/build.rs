include!("../../build/embed_icon.rs");

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    embed_manifest::embed_manifest_file("app.manifest").expect("failed to embed app.manifest");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set");
    embed_icon(&std::path::Path::new(&manifest_dir).join("../../assets/memreduct.ico"));
}