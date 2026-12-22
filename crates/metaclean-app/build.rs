fn main()
{
    println!("cargo:rerun-if-changed=metaclean.rc");
    println!("cargo:rerun-if-changed=assets/icons/app-icon.ico");
    println!("cargo:rerun-if-changed=assets/brand/metaclean-symbol-dark.svg");
    println!("cargo:rerun-if-changed=assets/brand/metaclean-symbol-light.svg");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
    {
        embed_resource::compile("metaclean.rc", embed_resource::NONE).manifest_optional().unwrap();
    }
}
