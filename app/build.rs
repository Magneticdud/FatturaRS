// Su Windows incorpora l'icona nell'eseguibile (Esplora risorse, collegamenti).
fn main() {
    println!("cargo:rerun-if-changed=assets/icona.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icona.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icona Windows non incorporata: {e}");
        }
    }
}
