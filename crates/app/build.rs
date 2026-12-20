use std::{env, path::PathBuf};

fn main() {
    let target = env::var("TARGET").unwrap();
    if !target.ends_with("windows-msvc") {
        return;
    }
    let icon = PathBuf::from("../../packaging/windows/belka.ico");
    let resource = PathBuf::from("../../packaging/windows/belka.rc");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", resource.display());
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("belka.res");
    let compiler = cc::windows_registry::find_tool(&target, "rc.exe")
        .expect("the Windows SDK resource compiler is required");
    let status = compiler
        .to_command()
        .args(["/nologo", "/fo"])
        .arg(&output)
        .arg(resource.file_name().unwrap())
        .current_dir(resource.parent().unwrap())
        .status()
        .expect("could not run the Windows SDK resource compiler");
    assert!(
        status.success(),
        "could not compile the Belka icon resource"
    );
    println!(
        "cargo:rustc-link-arg-bin=belka-desktop={}",
        output.display()
    );
}
