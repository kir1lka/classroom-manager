fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        let ico = std::path::Path::new("../../assets/student.ico");
        if ico.exists() {
            res.set_icon(ico.to_str().unwrap());
        }
        res.set("ProductName", "Classroom Manager (Student Agent)");
        res.set("FileDescription", "Classroom Manager — Student Tray Agent");
        let _ = res.compile();
    }
}
