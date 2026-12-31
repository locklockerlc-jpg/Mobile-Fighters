//! Falcon refuses a mod whose memory has no maximum.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        for arg in ["-zstack-size=131072", "--max-memory=16777216", "--export=falcon_on_event"] {
            println!("cargo:rustc-link-arg-cdylib={arg}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
