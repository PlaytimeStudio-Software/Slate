fn main() {
    println!("cargo:rerun-if-changed=../../build/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../build/icon.ico")
        .set("ProductName", "Slate")
        .set("FileDescription", "Slate screenwriting studio")
        .set("CompanyName", "Playtime Studio")
        .set("LegalCopyright", "Copyright (c) 2026 Playtime Studio. All rights reserved.");
    resource.compile().expect("the Windows resources compile");
}
