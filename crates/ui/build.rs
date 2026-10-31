fn main() {
    // Debug builds run from target/ without a signature, where a uiAccess manifest would make
    // Windows refuse to start the process. Only the installed release build requests UIAccess.
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:level='asInvoker' uiAccess='true'");
    }
}
