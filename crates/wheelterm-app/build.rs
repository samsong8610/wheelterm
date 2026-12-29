fn main() {
    let commit = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| String::from("unknown"));

    let profile = std::env::var("PROFILE").unwrap_or_else(|_| String::from("unknown"));
    let target = std::env::var("TARGET").unwrap_or_else(|_| String::from("unknown"));

    println!("cargo:rustc-env=WHEELTERM_GIT_COMMIT={commit}");
    println!("cargo:rustc-env=WHEELTERM_BUILD_PROFILE={profile}");
    println!("cargo:rustc-env=WHEELTERM_TARGET={target}");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
}
