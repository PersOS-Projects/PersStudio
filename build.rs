use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/persstudio.rc");
    println!("cargo:rerun-if-changed=assets/persstudio.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        build_console_worker();
        embed_resource::compile_for("assets/persstudio.rc", ["persstudio"], embed_resource::NONE)
            .manifest_required()
            .expect("embed the PersStudio Windows icon");
    }
}

fn build_console_worker() {
    println!("cargo:rerun-if-changed=src/runner_main.rs");
    println!("cargo:rerun-if-changed=src/run_worker.rs");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let mut compiler = Command::new(env::var_os("RUSTC").expect("Cargo Rust compiler"));
    compiler
        .args(["--edition=2024", "--target"])
        .arg(env::var_os("TARGET").expect("Cargo target triple"))
        .args(["-C", "opt-level=s", "-C", "strip=symbols", "-o"])
        .arg(output.join("console-worker.exe"))
        .arg("src/runner_main.rs");
    if let Some(linker) = env::var_os("RUSTC_LINKER") {
        let mut option = std::ffi::OsString::from("linker=");
        option.push(linker);
        compiler.arg("-C").arg(option);
    }
    let status = compiler
        .status()
        .expect("start the Rust console worker build");
    assert!(status.success(), "console worker build failed: {status}");
}
