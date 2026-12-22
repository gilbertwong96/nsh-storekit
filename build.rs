use std::{env, path::PathBuf, process::Command};

fn crate_dir() -> PathBuf {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    match std::fs::read_to_string(format!("{manifest}/nsh-source-dir")) {
        Ok(dir) => {
            println!("cargo:rerun-if-changed=nsh-source-dir");
            PathBuf::from(dir.trim())
        }
        Err(_) => PathBuf::from(manifest),
    }
}

fn main() {
    let source = crate_dir();
    println!(
        "cargo:rerun-if-changed={}",
        source.join("build.rs").display()
    );
    for file in [
        "swift/Bridge.swift",
        "swift/Models.swift",
        "swift/StoreKit.swift",
    ] {
        println!("cargo:rerun-if-changed={}", source.join(file).display());
    }
    println!("cargo:rerun-if-env-changed=IPHONEOS_DEPLOYMENT_TARGET");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");

    let target = env::var("TARGET").unwrap_or_default();
    let ios = env::var("IPHONEOS_DEPLOYMENT_TARGET").unwrap_or_else(|_| "15.0".into());
    let mac = env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "14.0".into());
    let (sdk, swift_target, platform) = match target.as_str() {
        "aarch64-apple-ios" => ("iphoneos", format!("arm64-apple-ios{ios}"), "iphoneos"),
        "aarch64-apple-ios-sim" => (
            "iphonesimulator",
            format!("arm64-apple-ios{ios}-simulator"),
            "iphonesimulator",
        ),
        "x86_64-apple-ios" => (
            "iphonesimulator",
            format!("x86_64-apple-ios{ios}-simulator"),
            "iphonesimulator",
        ),
        "aarch64-apple-darwin" => ("macosx", format!("arm64-apple-macos{mac}"), "macosx"),
        "x86_64-apple-darwin" => ("macosx", format!("x86_64-apple-macos{mac}"), "macosx"),
        _ => return,
    };

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let sdk_path = run("xcrun", &["--sdk", sdk, "--show-sdk-path"]);
    let lib = out.join("libnsh_storekit_bridge.a");
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            sdk,
            "swiftc",
            "-emit-library",
            "-static",
            "-parse-as-library",
            "-O",
            "-swift-version",
            "5",
            "-module-name",
            "NshStoreKitBridge",
            "-target",
            &swift_target,
            "-sdk",
            &sdk_path,
            "-o",
        ])
        .arg(&lib)
        .arg(source.join("swift/Bridge.swift"))
        .arg(source.join("swift/Models.swift"))
        .arg(source.join("swift/StoreKit.swift"))
        .status()
        .expect("run swiftc");
    assert!(status.success(), "swiftc failed building NshStoreKitBridge");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=nsh_storekit_bridge");
    println!("cargo:rustc-link-search=native={sdk_path}/usr/lib/swift");
    let swiftc = PathBuf::from(run("xcrun", &["--find", "swiftc"]));
    if let Some(toolchain) = swiftc.parent().and_then(|bin| bin.parent()) {
        println!(
            "cargo:rustc-link-search=native={}",
            toolchain.join("lib/swift").join(platform).display()
        );
    }
    let runtime = match sdk {
        "iphoneos" => Some("clang_rt.ios"),
        "iphonesimulator" => Some("clang_rt.iossim"),
        _ => None,
    };
    if let Some(runtime) = runtime {
        let resources = run("xcrun", &["--sdk", sdk, "clang", "--print-resource-dir"]);
        println!("cargo:rustc-link-search=native={resources}/lib/darwin");
        println!("cargo:rustc-link-lib={runtime}");
    }
    println!("cargo:rustc-link-lib=framework=StoreKit");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

fn run(program: &str, args: &[&str]) -> String {
    let output = Command::new(program)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("{program}: {error}"));
    assert!(
        output.status.success(),
        "{program} {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf-8 command output")
        .trim()
        .to_owned()
}
