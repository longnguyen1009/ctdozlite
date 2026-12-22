use std::io::Write;
use zalo_rust::extension_manifest::ExtensionTier;
use zalo_rust::extension_store::{
    install_extension_archive, is_allowed_store_url, sha256_hex, uninstall_extension, StoreEntry,
};

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opt = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zw.start_file(*name, opt).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    buf
}

fn sample_entry(id: &str, archive: &[u8]) -> StoreEntry {
    StoreEntry {
        id: id.into(),
        name: "Demo".into(),
        version: "1.0.0".into(),
        author: "Dev".into(),
        description: "Test".into(),
        tier: ExtensionTier::Declarative,
        permissions: vec![],
        download_url: "https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/demo.zip"
            .into(),
        sha256: sha256_hex(archive),
        preview_colors: vec![],
    }
}

#[test]
fn store_url_allowlist_blocks_non_github_and_plain_http() {
    assert!(is_allowed_store_url(
        "https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/registry/extensions.json"
    ));
    assert!(is_allowed_store_url(
        "https://objects.githubusercontent.com/pkg.zip"
    ));
    assert!(!is_allowed_store_url(
        "http://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/registry/extensions.json"
    ));
    assert!(!is_allowed_store_url("https://evil.example.com/pkg.zip"));
}

#[test]
fn store_install_rejects_zip_slip_and_bad_sha256() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");

    let good_zip = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo"}"#,
    )]);
    let mut bad_sha = sample_entry("demo", &good_zip);
    bad_sha.sha256 = "0".repeat(64);
    assert!(install_extension_archive(&ext_dir, &bad_sha, &good_zip).is_err());

    let slip_zip = build_zip(&[
        (
            "manifest.json",
            br#"{"manifest_version":1,"id":"slip","name":"Slip"}"#,
        ),
        ("../escape.txt", b"pwn"),
    ]);
    let slip_entry = sample_entry("slip", &slip_zip);
    let err = install_extension_archive(&ext_dir, &slip_entry, &slip_zip).unwrap_err();
    assert!(err.contains("zip-slip"), "{err}");
    assert!(!ext_dir.join("escape.txt").exists());
}

#[test]
fn store_update_preserves_existing_storage_json() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");

    let v1 = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"1.0.0"}"#,
    )]);
    let installed = install_extension_archive(&ext_dir, &sample_entry("demo", &v1), &v1).unwrap();
    std::fs::write(installed.join("storage.json"), r#"{"token":"kept"}"#).unwrap();

    let v2 = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"2.0.0"}"#,
    )]);
    install_extension_archive(&ext_dir, &sample_entry("demo", &v2), &v2).unwrap();
    let kept = std::fs::read_to_string(installed.join("storage.json")).unwrap();
    assert!(kept.contains("kept"));

    uninstall_extension(&ext_dir, "demo").unwrap();
    assert!(!installed.exists());
}
