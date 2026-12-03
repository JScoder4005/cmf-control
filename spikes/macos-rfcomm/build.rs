// macOS kills (TCC) any process touching Bluetooth without an
// NSBluetoothAlwaysUsageDescription. A bare CLI binary has no bundle, so embed
// the Info.plist into the __TEXT,__info_plist section at link time.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let plist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Info.plist");
        println!("cargo:rerun-if-changed={}", plist.display());
        println!("cargo:rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,{}", plist.display());
    }
}
