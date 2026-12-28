fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    for file in ["luma.ico", "luma.manifest"] {
        println!("cargo:rerun-if-changed={file}");
    }
    winresource::WindowsResource::new()
        .set_icon("luma.ico")
        .set_manifest_file("luma.manifest")
        .set("ProductName", "Luma Preview")
        .set("FileDescription", "Luma Preview • Windows 11")
        .set("OriginalFilename", "Luma.exe")
        .set("LegalCopyright", "Luma and Smooth contributors • GPL-3.0")
        .compile()
        .expect("The icon and least-privilege manifest are required");
}
