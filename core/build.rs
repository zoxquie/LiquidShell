// Exposes brand.toml as compile-time environment variables.
fn main() {
    // Every change to the shell module gets its own window class, so a new version never
    // talks to an older copy that Explorer still has loaded.
    let mut h = 0xcbf29ce484222325u64;
    for f in ["../tap/src/lib.rs", "../tap/src/xaml.rs", "src/protocol.rs"] {
        println!("cargo:rerun-if-changed={f}");
        for b in std::fs::read(f).unwrap_or_default().into_iter().filter(|b| *b != b'\r') { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
    }
    println!("cargo:rustc-env=MODULE_REV={:08x}", h as u32);
    println!("cargo:rerun-if-changed=../brand.toml");
    let text = std::fs::read_to_string("../brand.toml").expect("brand.toml");
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if k.starts_with('#') { continue; }
            println!("cargo:rustc-env=BRAND_{}={}", k.to_uppercase(), v.trim().trim_matches('"'));
        }
    }
}
