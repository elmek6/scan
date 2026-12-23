//! Puts the program's icon (and its name) into the
//! executable, so Explorer, the taskbar and shortcuts show it. Windows only.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/app/scanplus.ico");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../assets/app/scanplus.ico");
        resource.set("ProductName", "Scan+");
        resource.set("FileDescription", "Scan+");
        if let Err(error) = resource.compile() {
            // a missing resource compiler must not stop the build: the program just has no icon
            println!("cargo:warning=the icon was not embedded: {error}");
        }
    }
}
