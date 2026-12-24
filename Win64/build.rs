use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    assert_eq!(
        env::var("CARGO_CFG_TARGET_ARCH").unwrap(),
        "x86_64",
        "Windows x64 required"
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let obj = out.join(if msvc { "win.res" } else { "win.o" });
    let mut cmd = if msvc {
        println!("cargo:rustc-link-arg=/MANIFEST:NO");
        let mut c = Command::new("rc.exe");
        c.arg("/nologo")
            .arg("/fo")
            .arg(&obj)
            .arg("assets/windows.rc");
        c
    } else {
        let mut c = Command::new(
            env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into()),
        );
        c.args(["-i", "assets/windows.rc", "-O", "coff", "-o"])
            .arg(&obj);
        c
    };
    assert!(cmd
        .status()
        .expect("Windows resource compiler required")
        .success());
    println!("cargo:rustc-link-arg={}", obj.display());
}
