use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=rustsense-service.rc");
    println!("cargo:rerun-if-changed=../../resources/rustsense.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!(
            "cargo:warning=rc.exe not found; skipping Windows icon/version resource embedding"
        );
        return;
    };

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));
    let res_path = out_dir.join("rustsense-service.res");
    let status = Command::new(rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg("rustsense-service.rc")
        .status();

    match status {
        Ok(s) if s.success() => {
            println!(
                "cargo:rustc-link-arg-bin=rustsense-service={}",
                res_path.display()
            );
        }
        Ok(s) => {
            println!("cargo:warning=rc.exe exited with {s}");
        }
        Err(e) => {
            println!("cargo:warning=failed to run rc.exe: {e}");
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut candidates = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&kits) {
        for entry in entries.flatten() {
            let p = entry.path().join("x64").join("rc.exe");
            if p.exists() {
                candidates.push(p);
            }
        }
    }
    candidates.sort();
    candidates.pop()
}
