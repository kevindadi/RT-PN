fn main() {
    // Windows defaults to a 1 MiB main-thread stack (vs 8 MiB on Linux/macOS),
    // which GPUI + gpui-component's deep layout trees easily exceed in debug builds.
    // Reserve a 16 MiB stack on Windows targets so both dev and release runs are safe.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" {
        if target_env == "msvc" {
            println!("cargo:rustc-link-arg=/STACK:16777216");
        } else if target_env == "gnu" {
            println!("cargo:rustc-link-arg=-Wl,--stack,16777216");
        }
    }
}
