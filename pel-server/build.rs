#[cfg(windows)]
fn main() {
    // Embed the PEL icon into the Windows executable (Explorer/taskbar icon).
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/pel.ico");
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed application icon: {}", e);
    }
}

#[cfg(not(windows))]
fn main() {}
