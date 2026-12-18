use std::{env, path::PathBuf, process::Command};

pub fn embed() {
    println!("cargo:rerun-if-changed=../../brand/honghud.rc");
    println!("cargo:rerun-if-changed=../../brand/honghud.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (mut compiler, resource) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let resource = out.join("honghud.res");
        let mut rc = Command::new("rc.exe");
        rc.args(["/nologo", "/c65001", "/fo"]).arg(&resource).arg("honghud.rc");
        (rc, resource)
    } else {
        let resource = out.join("honghud.o");
        let mut rc = Command::new("windres");
        println!("cargo:rerun-if-env-changed=WINDRES_PREPROCESSOR");
        if let Some(cpp) = env::var_os("WINDRES_PREPROCESSOR") {
            rc.arg("--preprocessor").arg(cpp);
        }
        rc.args(["--codepage", "65001", "-i", "honghud.rc", "-O", "coff", "-o"]).arg(&resource);
        (rc, resource)
    };
    let status = compiler.current_dir("../../brand").status()
        .expect("Windows resource compiler is required (windres or rc.exe)");
    assert!(status.success(), "Failed to compile HongHUD Windows resources");
    println!("cargo:rustc-link-arg={}", resource.display());
}
