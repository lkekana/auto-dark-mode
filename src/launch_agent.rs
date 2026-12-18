use std::fs;
use std::io;
use std::path::PathBuf;

pub const LABEL: &str = "com.lkekana.autodarkmode";
const TEMPLATE: &str = include_str!("../assets/com.lkekana.autodarkmode.plist");

pub fn plist_path() -> Option<PathBuf> {
    dirs::home_dir().map(|home| {
        home.join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist"))
    })
}

pub fn is_enabled() -> bool {
    plist_path().is_some_and(|p| p.exists())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn render_plist() -> io::Result<String> {
    let exe = std::env::current_exe()?;
    let exe = exe.to_str().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "executable path is not UTF-8")
    })?;
    Ok(TEMPLATE.replace("{{EXECUTABLE_PATH}}", &xml_escape(exe)))
}

pub fn enable() -> io::Result<()> {
    let path =
        plist_path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory"))?;
    let contents = render_plist()?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&path, contents)
}

pub fn disable() -> io::Result<()> {
    let Some(path) = plist_path() else {
        return Ok(());
    };
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}
