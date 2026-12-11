use std::process::Command;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-search=framework=/System/Library/PrivateFrameworks");

        if let Ok(output) = Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
        {
            let sdk_path = String::from_utf8_lossy(&output.stdout).trim().to_string();

            if !sdk_path.is_empty() {
                let private_path = format!("{sdk_path}/System/Library/PrivateFrameworks");

                if std::path::Path::new(&private_path).exists() {
                    println!("cargo:rustc-link-search=framework={private_path}");
                }
            }
        }
    }
}
