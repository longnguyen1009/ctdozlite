//! Updates of `.deb` and `.rpm` installations on Linux.
#![cfg(target_os = "linux")]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use zalo_rust::linux_package::{
    dpkg_says_ours, install_failure, install_with, keep_package_assets, needs_legacy_build,
    without_deleted_mark, PackageFormat,
};
use zalo_rust::updater::parse_github_release_value;

const EXE: &str = "/usr/bin/ctdozlite";

/// Asset names of a real release, as published by `ci-release.yml`.
fn release() -> Value {
    let assets: Vec<Value> = [
        "ctdozlite-0.2.0-1.x86_64.rpm",
        "ctdozlite-0.2.0-linux-x86_64-legacy-glibc2.31.tar.gz",
        "ctdozlite-0.2.0-linux-x86_64.tar.gz",
        "ctdozlite-0.2.0-macos-arm64.dmg",
        "ctdozlite-0.2.0-setup-windows-x86_64.exe",
        "ctdozlite-0.2.0-x86_64.AppImage",
        "ctdozlite_0.2.0_amd64.deb",
        "ctdozlite_0.2.0_legacy_glibc2.31_amd64.deb",
        "latest.json",
        "SHA256SUMS.txt",
    ]
    .iter()
    .map(|name| json!({"name": name, "browser_download_url": format!("https://example.invalid/{name}"), "size": 1}))
    .collect();
    json!({"tag_name": "v0.2.0", "assets": assets})
}

fn chosen(release: &Value) -> (Option<String>, Option<String>) {
    let meta = parse_github_release_value(release, "0.1.9", "o/r", "linux", "x86_64", false);
    (meta.asset_name, meta.sha256sums_url)
}

#[test]
fn packages_are_updated_with_their_own_format() {
    for (format, legacy, expected) in [
        (PackageFormat::Deb, false, "ctdozlite_0.2.0_amd64.deb"),
        (
            PackageFormat::Deb,
            true,
            "ctdozlite_0.2.0_legacy_glibc2.31_amd64.deb",
        ),
        (PackageFormat::Rpm, false, "ctdozlite-0.2.0-1.x86_64.rpm"),
        // There is no legacy rpm: the regular one is the only candidate.
        (PackageFormat::Rpm, true, "ctdozlite-0.2.0-1.x86_64.rpm"),
    ] {
        let mut release = release();
        keep_package_assets(&mut release, format, legacy);
        let (asset, checksums) = chosen(&release);
        assert_eq!(
            asset.as_deref(),
            Some(expected),
            "{format:?} legacy={legacy}"
        );
        assert!(checksums.is_some(), "SHA256SUMS.txt must stay available");
        assert!(format.matches(expected));
    }
}

#[test]
fn a_release_without_a_matching_package_offers_no_download() {
    let mut release = json!({"tag_name": "v0.2.0", "assets": [
        {"name": "ctdozlite-0.2.0-x86_64.AppImage", "browser_download_url": "https://example.invalid/a"},
    ]});
    keep_package_assets(&mut release, PackageFormat::Deb, false);
    assert_eq!(chosen(&release).0, None);
}

#[test]
fn unpackaged_builds_still_get_the_appimage() {
    let (asset, _) = chosen(&release());
    assert_eq!(asset.as_deref(), Some("ctdozlite-0.2.0-x86_64.AppImage"));
}

#[test]
fn only_our_own_package_counts_as_owner() {
    let exe = Path::new(EXE);
    assert!(dpkg_says_ours("ctdozlite: /usr/bin/ctdozlite\n", exe));
    assert!(dpkg_says_ours("ctdozlite:amd64: /usr/bin/ctdozlite\n", exe));
    assert!(dpkg_says_ours(
        "other, ctdozlite: /usr/bin/ctdozlite\n",
        exe
    ));
    assert!(!dpkg_says_ours(
        "ctdozlite-extra: /usr/bin/ctdozlite\n",
        exe
    ));
    assert!(!dpkg_says_ours(
        "ctdozlite: /usr/bin/ctdozlite-helper\n",
        exe
    ));
    assert!(!dpkg_says_ours("", exe));
}

#[test]
fn a_replaced_executable_is_still_found() {
    assert_eq!(
        without_deleted_mark(PathBuf::from("/usr/bin/ctdozlite (deleted)")),
        PathBuf::from(EXE)
    );
    assert_eq!(without_deleted_mark(PathBuf::from(EXE)), PathBuf::from(EXE));
}

#[test]
fn old_glibc_gets_the_legacy_build() {
    assert!(needs_legacy_build("2.31"));
    assert!(needs_legacy_build("2.34"));
    assert!(!needs_legacy_build("2.35"));
    assert!(!needs_legacy_build("2.43"));
    assert!(!needs_legacy_build("unknown"));
    assert!(!needs_legacy_build(""));
}

#[test]
fn failures_say_what_happened() {
    assert!(install_failure(
        Some(126),
        "Error executing command as another user: Request dismissed"
    )
    .contains("đóng hộp thoại mật khẩu"));
    assert!(install_failure(Some(127), "Not authorized\n").contains("Not authorized"));
    let message = install_failure(
        Some(100),
        "Reading package lists...\nE: Unable to locate file\n\n",
    );
    assert!(message.contains("E: Unable to locate file"), "{message}");
    assert!(!install_failure(None, "").is_empty());
}

/// Runs the privileged step without root: `env` stands in for `pkexec`, the script for apt.
async fn install_through(script: &str, package: &[u8]) -> (Result<(), String>, String) {
    let dir = tempfile::tempdir().unwrap();
    let (program, log) = (dir.path().join("apt"), dir.path().join("log"));
    let text = format!("#!/bin/sh\nlog=$(dirname \"$0\")/log\n{script}\n");
    std::fs::write(&program, text).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let command = [program.to_str().unwrap(), "install"];
    let result = install_with("env", PackageFormat::Deb, package, &command).await;
    (result, std::fs::read_to_string(log).unwrap_or_default())
}

#[tokio::test]
async fn the_package_manager_reads_the_verified_bytes_from_a_private_copy() {
    let package: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    let script = r#"{ echo "$1"; echo "$2"; stat -c %a "$2" "$(dirname "$2")"; sha256sum < "$2"; } > "$log""#;
    let (result, log) = install_through(script, &package).await;
    assert_eq!(result, Ok(()));
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines[0], "install");
    assert!(lines[1].ends_with("/ctdozlite.deb"), "{log}");
    assert_eq!(
        lines[2..4],
        ["644", "755"],
        "only its owner may write the copy"
    );
    let expected = <sha2::Sha256 as sha2::Digest>::digest(&package);
    assert_eq!(lines[4], format!("{expected:x}  -"));
    assert!(!Path::new(lines[1]).exists(), "the copy must be removed");
}

#[tokio::test]
async fn a_failing_package_manager_is_reported_and_leaves_no_copy() {
    let script = r#"echo "$2" > "$log"; echo "E: Unmet dependencies" >&2; exit 100"#;
    let (result, log) = install_through(script, b"!<arch>\n").await;
    assert!(result.unwrap_err().contains("E: Unmet dependencies"));
    assert!(!Path::new(log.trim()).exists());
}
