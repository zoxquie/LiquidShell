use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=../brand.toml");
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-env-changed=LS_TAP_DLL");
    if env::var("CARGO_CFG_WINDOWS").is_err() { return; }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let brand = fs::read_to_string("../brand.toml").unwrap();
    let get = |k: &str| brand.lines().filter_map(|l| l.split_once('=')).find(|(a, _)| a.trim() == k).map(|(_, v)| v.trim().trim_matches('"').to_string()).unwrap_or_default();
    // The shell module is embedded so the product stays a single executable.
    let profile = env::var("PROFILE").unwrap();
    let dll = env::var("LS_TAP_DLL").map(PathBuf::from).unwrap_or_else(|_| out.ancestors().find(|p| p.ends_with(&profile)).unwrap().join("ls_tap.dll"));
    println!("cargo:rerun-if-changed={}", dll.display());
    if !dll.exists() { panic!("Build the shell module first: cargo build --release -p ls-tap (looked in {})", dll.display()); }
    println!("cargo:rustc-env=TAP_DLL={}", dll.canonicalize().unwrap().display());
    // Icon, manifest and version details.
    let ver = get("version"); let v4 = format!("{},0", ver.replace('.', ","));
    let res = PathBuf::from("res").canonicalize().unwrap();
    let p = |s: &str| res.join(s).display().to_string().replace('\\', "/").replace("//?/", "");
    let rc = format!("1 ICON \"{}\"\n2 ICON \"{}\"\n3 ICON \"{}\"\n4 ICON \"{}\"\n1 24 \"{}\"\n1 VERSIONINFO\nFILEVERSION {v4}\nPRODUCTVERSION {v4}\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904B0\"\nBEGIN\nVALUE \"CompanyName\", \"{}\"\nVALUE \"FileDescription\", \"{}\"\nVALUE \"FileVersion\", \"{ver}\"\nVALUE \"ProductName\", \"{}\"\nVALUE \"ProductVersion\", \"{ver}\"\nEND\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n", p("app.ico"), p("tray-paused.ico"), p("tray-white.ico"), p("tray-black.ico"), p("app.manifest"), get("publisher"), get("name"), get("name"));
    let rcf = out.join("app.rc"); fs::write(&rcf, rc).unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        let o = out.join("app_res.o");
        let tool = env::var("WINDRES").unwrap_or_else(|_| if cfg!(windows) { "windres".into() } else { "x86_64-w64-mingw32-windres".into() });
        assert!(Command::new(tool).arg(&rcf).args(["-O", "coff", "-o"]).arg(&o).status().expect("windres").success());
        println!("cargo:rustc-link-arg-bins={}", o.display());
    } else {
        let o = out.join("app.res");
        assert!(Command::new(env::var("RC").unwrap_or("rc.exe".into())).args(["/nologo", "/fo"]).arg(&o).arg(&rcf).status().expect("rc.exe (run from a Visual Studio developer prompt)").success());
        println!("cargo:rustc-link-arg-bins={}", o.display());
    }
}
