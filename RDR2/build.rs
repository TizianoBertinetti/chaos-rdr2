//! Mete el ícono dentro del `.exe`, así se ve en el Explorador y en la barra de tareas.

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_optional().expect("no se pudo incluir el ícono");
}
