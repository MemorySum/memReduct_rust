include!("../../build/embed_icon.rs");

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.test.manifest");
    println!("cargo:rerun-if-env-changed=MEMREDUCT_TEST_MANIFEST");
    // The test harness is built from the same manifest, and one that asks for
    // administrator rights keeps it from running at all; the tests need no
    // privileges, so they get a manifest that only drops that request.
    let manifest = if std::env::var_os("MEMREDUCT_TEST_MANIFEST").is_some() {
        "app.test.manifest"
    } else {
        "app.manifest"
    };
    embed_manifest::embed_manifest_file(manifest).expect("failed to embed the manifest");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set");
    embed_icon(&std::path::Path::new(&manifest_dir).join("../../assets/memreduct.ico"));
}