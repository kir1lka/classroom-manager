fn main() {
    #[cfg(windows)]
    {
        let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let repo_root = manifest_dir.parent().unwrap().parent().unwrap();
        let ico = repo_root.join("assets").join("student.ico");
        println!("cargo:rerun-if-changed={}", ico.display());
        let mut res = winresource::WindowsResource::new();
        if ico.exists() {
            res.set_icon(ico.to_str().unwrap());
        }
        res.set("ProductName", "Classroom Manager (Student Agent)");
        res.set("FileDescription", "Classroom Manager — Student Tray Agent");
        let _ = res.compile();
    }
}
