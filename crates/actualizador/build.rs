//! En la consola enlaza el curl de devkitPro. En la PC no hay red, salvo que
//! `ACTUALIZADOR_CURL_PC` diga dónde está la biblioteca de curl, para probar contra GitHub.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(con_curl)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=ACTUALIZADOR_CURL_PC");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("horizon") {
        println!("cargo:rustc-cfg=con_curl");
        println!("cargo:rustc-link-search=native=/opt/devkitpro/portlibs/switch/lib");
        for lib in ["curl", "z"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    } else if let Ok(curl) = std::env::var("ACTUALIZADOR_CURL_PC") {
        println!("cargo:rustc-cfg=con_curl");
        println!("cargo:rustc-link-arg={curl}");
    }
}
