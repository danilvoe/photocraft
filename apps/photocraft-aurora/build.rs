//! Aurora's booster (`invoker`, `X-Nemo-Application-Type=silica-qt5`) finds the entry point in
//! the dynamic symbol table, so an ARM build must export it. The desktop host build does not
//! need the flag and keeps its smaller symbol table.

fn main() {
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if matches!(arch.as_str(), "arm" | "aarch64") {
        println!("cargo:rustc-link-arg=-Wl,--export-dynamic");
    }
}
