#![cfg(target_os = "macos")]

use std::{env, path::PathBuf, process::Command};

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} {args:?} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[test]
fn swift_mapping_helpers_match_the_documented_contract() -> Result<(), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sdk = run("xcrun", &["--sdk", "macosx", "--show-sdk-path"])?;
    let arch = match env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        other => return Err(format!("unsupported macOS test arch {other}")),
    };
    let target = format!("{arch}-apple-macos14.0");
    let out = env::temp_dir().join(format!("nsh-storekit-swift-mapping-{}", std::process::id()));
    std::fs::create_dir_all(&out).map_err(|error| format!("create {}: {error}", out.display()))?;
    let binary = out.join("swift-mapping-tests");
    let models = root.join("swift/Models.swift");
    let harness = root.join("tests/swift_mapping.swift");

    let output = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "5",
            "-suppress-warnings",
            "-target",
            &target,
            "-sdk",
            &sdk,
        ])
        .arg(&models)
        .arg(&harness)
        .arg("-o")
        .arg(&binary)
        .output()
        .map_err(|error| format!("swiftc: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "swiftc failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let run = Command::new(&binary)
        .output()
        .map_err(|error| format!("run swift mapping tests: {error}"))?;
    let _ = std::fs::remove_dir_all(&out);
    if !run.status.success() {
        return Err(format!(
            "swift mapping tests failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        ));
    }
    let stdout = String::from_utf8_lossy(&run.stdout);
    if !stdout.contains("swift mapping tests passed") {
        return Err(format!("unexpected output: {stdout}"));
    }
    Ok(())
}
