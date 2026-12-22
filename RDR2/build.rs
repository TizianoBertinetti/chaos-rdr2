//! Mete el ícono y la información de versión dentro del `.exe`.
//! La versión sale del `Cargo.toml` del workspace: no se escribe en ningún otro lado.

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let version = |key: &str| format!("VER_{key}={}", std::env::var(format!("CARGO_PKG_VERSION_{key}")).expect("versión de Cargo"));
    embed_resource::compile("app.rc", [version("MAJOR"), version("MINOR"), version("PATCH")]).manifest_optional().expect("no se pudo incluir el ícono y la versión");
}
