use std::path::Path;

pub fn doctor(cwd: &Path) -> anyhow::Result<()> {
    println!("Nirmaan doctor");
    println!("OS: {}", std::env::consts::OS);
    println!("Architecture: {}", std::env::consts::ARCH);
    println!("Working directory: {}", cwd.display());
    println!("git: {}", tool_status("git"));
    println!("gh: {}", tool_status("gh"));
    println!("rust: {}", tool_status("rustc"));
    Ok(())
}

fn tool_status(name: &str) -> &'static str {
    if which::which(name).is_ok() {
        "available"
    } else {
        "missing"
    }
}
