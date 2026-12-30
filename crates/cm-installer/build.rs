use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dist_dir = repo_root.join("dist");

    let teacher_src = dist_dir.join("ClassroomTeacher.exe");
    let student_src = dist_dir.join("ClassroomStudent.exe");
    let fw_src = repo_root.join("scripts").join("setup_firewall.ps1");

    println!("cargo:rerun-if-changed={}", teacher_src.display());
    println!("cargo:rerun-if-changed={}", student_src.display());
    println!("cargo:rerun-if-changed={}", fw_src.display());
    println!("cargo:rerun-if-changed={}", repo_root.join("assets").join("teacher_icon.png").display());
    println!("cargo:rerun-if-changed={}", repo_root.join("assets").join("student_icon.png").display());

    // Copy real EXEs if built, otherwise emit empty placeholders so `cargo test --workspace` works cleanly.
    let copy_or_stub = |src: &PathBuf, dst_name: &str| {
        let dst = out_dir.join(dst_name);
        if src.is_file() {
            let _ = fs::copy(src, &dst);
        } else {
            let _ = fs::write(&dst, b"");
        }
    };
    copy_or_stub(&teacher_src, "ClassroomTeacher.exe");
    copy_or_stub(&student_src, "ClassroomStudent.exe");
    copy_or_stub(&fw_src, "setup_firewall.ps1");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        let ico = repo_root.join("assets").join("teacher.ico");
        if ico.exists() {
            res.set_icon(ico.to_str().unwrap());
        }
        res.set("ProductName", "Classroom Manager Installer");
        res.set("FileDescription", "Classroom Manager — Unified Setup");
        let _ = res.compile();
    }
}
