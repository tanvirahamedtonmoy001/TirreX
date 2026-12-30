//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/tirrex.ico")
        // The tools: their numbers are in `suite::of`.
        .set_icon_with_id("res/files.ico", "2")
        .set_icon_with_id("res/archives.ico", "3")
        .set_icon_with_id("res/tasks.ico", "4")
        .set_icon_with_id("res/cleaner.ico", "5")
        // For the desktop: their numbers are in `suite::defaults`.
        .set_icon_with_id("res/pc.ico", "6")
        .set_icon_with_id("res/bin.ico", "7")
        .set_icon_with_id("res/bin-full.ico", "8")
        .set_icon_with_id("res/home.ico", "9")
        .set_icon_with_id("res/network.ico", "10")
        .set_icon_with_id("res/disk.ico", "11")
        .set_manifest_file("res/tirrex.manifest")
        .set("ProductName", "TirreX")
        .set("FileDescription", "TirreX")
        .set("CompanyName", "Tanvir Ahamed Tonmoy")
        .set("OriginalFilename", "TirreX.exe")
        .set("InternalName", "tirrex")
        .set("LegalCopyright", "(c) 2026 Tanvir Ahamed Tonmoy and others. GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
    one_manifest();
}

/// GCC for Windows adds a manifest of its own to every program. Two of them cannot be merged, and then the icon and the
/// settings for Windows are at risk. GCC takes the first `default-manifest.o` it finds, so it finds an empty one.
fn one_manifest() {
    let is = |k: &str, v: &str| std::env::var(k).is_ok_and(|x| x == v);
    if !(is("CARGO_CFG_TARGET_ENV", "gnu") && is("CARGO_CFG_TARGET_ARCH", "x86_64")) || is("CARGO_CFG_TARGET_ABI", "llvm") {
        return;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("gcc");
    // The header of an object file for x64, with nothing in it.
    let mut empty = [0u8; 20];
    empty[..2].copy_from_slice(&0x8664u16.to_le_bytes());
    if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("default-manifest.o"), empty)).is_ok() {
        println!("cargo:rustc-link-arg=-static-libgcc");
        println!("cargo:rustc-link-arg=-B{}", dir.display().to_string().replace('\\', "/"));
    }
}
