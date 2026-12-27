// Компилирует ресурсы Windows (значок и сведения о программе) и подключает их к exe.
fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out_dir.join("app.res");
    let mut rc: Option<std::path::PathBuf> = None;
    // Ищем rc.exe в наборах Windows SDK.
    for base in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        if let Ok(rd) = std::fs::read_dir(base) {
            let mut versions: Vec<_> = rd.flatten().map(|e| e.path()).collect();
            versions.sort();
            versions.reverse();
            for v in versions {
                let p = v.join("x64").join("rc.exe");
                if p.is_file() {
                    rc = Some(p);
                    break;
                }
            }
        }
        if rc.is_some() {
            break;
        }
    }
    let Some(rc) = rc else {
        println!("cargo:warning=rc.exe не найден, ресурсы exe не добавлены");
        return;
    };
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let manifest = std::path::Path::new(&manifest_dir);
    let status = std::process::Command::new(&rc)
        .current_dir(manifest)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("app.rc")
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
        _ => println!("cargo:warning=не удалось собрать app.res"),
    }
}
