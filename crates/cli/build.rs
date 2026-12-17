fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    embed_manifest::embed_manifest_file("app.manifest").expect("failed to embed app.manifest");
}
