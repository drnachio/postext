//! Give the macOS session library a relocatable install name. Otherwise
//! a C consumer records Cargo's absolute release/deps path, which another
//! build can replace with a different feature selection.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_VENDOR").as_deref() == Ok("apple") {
        println!("cargo::rustc-link-arg-cdylib=-Wl,-install_name,@rpath/libpostext_session.dylib");
    }
}
