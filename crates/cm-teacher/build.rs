fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        let ico = std::path::Path::new("../../assets/teacher.ico");
        if ico.exists() {
            res.set_icon(ico.to_str().unwrap());
        }
        res.set("ProductName", "Classroom Manager (Teacher)");
        res.set("FileDescription", "Classroom Manager — Teacher Console");
        let _ = res.compile();
    }
}
