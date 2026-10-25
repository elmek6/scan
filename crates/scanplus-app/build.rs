//! Compiles the Slint interface and puts the program's icon (and its name) into the
//! executable, so Explorer, the taskbar and shortcuts show it. The icon part is Windows only.

fn main() {
    println!("cargo:rerun-if-changed=ui");
    if let Err(error) = slint_build::compile("ui/main.slint") {
        eprintln!("the Slint interface did not compile: {error}");
        std::process::exit(1);
    }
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
