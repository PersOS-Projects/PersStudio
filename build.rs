fn main() {
    println!("cargo:rerun-if-changed=assets/persstudio.rc");
    println!("cargo:rerun-if-changed=assets/persstudio.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for("assets/persstudio.rc", ["persstudio"], embed_resource::NONE)
            .manifest_required()
            .expect("embed the PersStudio Windows icon");
    }
}
