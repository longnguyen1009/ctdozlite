use zalo_rust::extension_manifest::{
    validate_extension_dir, validate_runtime_command, ExtensionPermission, ExtensionRegistry,
    ExtensionStateStore, ExtensionTier, RuntimeSpec,
};

#[test]
fn discovers_declarative_and_sidecar_extensions_and_legacy_themes() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");
    let themes_dir = tmp.path().join("themes");

    let qr_dir = ext_dir.join("quick-hi");
    std::fs::create_dir_all(&qr_dir).unwrap();
    std::fs::write(
        qr_dir.join("manifest.json"),
        r#"{
            "manifest_version": 1,
            "id": "quick-hi",
            "name": "Quick Hi",
            "tier": "declarative",
            "contributes": { "quick_replies": "quick_replies.json" }
        }"#,
    )
    .unwrap();
    std::fs::write(
        qr_dir.join("quick_replies.json"),
        r#"[{"trigger":"/hi","label":"Chào","text":"Xin chào!"}]"#,
    )
    .unwrap();

    let legacy_theme = themes_dir.join("neon");
    std::fs::create_dir_all(&legacy_theme).unwrap();
    std::fs::write(
        legacy_theme.join("theme.json"),
        r#"{"schema_version":1,"id":"neon","name":"Neon"}"#,
    )
    .unwrap();

    let mut state = ExtensionStateStore::default();
    let reg = ExtensionRegistry::discover(&ext_dir, &themes_dir, &mut state);
    assert!(reg.extensions.iter().any(|e| e.manifest.id == "quick-hi"));
    assert!(reg.extensions.iter().any(|e| e.manifest.id == "neon"));
    assert_eq!(reg.active_quick_replies().len(), 1);
}

#[test]
fn runtime_command_policy_rejects_shell_and_traversal() {
    let tmp = tempfile::tempdir().unwrap();
    let bin_dir = tmp.path().join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let bin_file = if cfg!(windows) {
        bin_dir.join("demo.exe")
    } else {
        bin_dir.join("demo")
    };
    std::fs::write(&bin_file, b"stub").unwrap();

    let ok_native = validate_runtime_command(
        tmp.path(),
        &RuntimeSpec {
            command: "./bin/demo".into(),
            args: vec![],
        },
    )
    .expect("local binary allowed");
    assert!(ok_native.is_native_binary);

    let ok_py = validate_runtime_command(
        tmp.path(),
        &RuntimeSpec {
            command: "python".into(),
            args: vec!["main.py".into()],
        },
    )
    .expect("python allowed");
    assert!(!ok_py.is_native_binary);

    for bad in ["cmd", "cmd.exe", "powershell", "/bin/sh", "../outside.exe", "./../outside.exe"] {
        assert!(
            validate_runtime_command(
                tmp.path(),
                &RuntimeSpec {
                    command: bad.into(),
                    args: vec![],
                }
            )
            .is_err(),
            "expected {bad} to be rejected"
        );
    }
}

#[test]
fn permission_escalation_disables_extension() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");
    let tg_dir = ext_dir.join("tg-chat");
    std::fs::create_dir_all(&tg_dir).unwrap();
    std::fs::write(
        tg_dir.join("manifest.json"),
        r#"{
            "manifest_version": 1,
            "id": "tg-chat",
            "name": "Telegram",
            "tier": "sidecar",
            "permissions": ["ui.tab", "chat.read_current"],
            "runtime": { "command": "python", "args": ["main.py"] }
        }"#,
    )
    .unwrap();

    let mut state = ExtensionStateStore::default();
    state.grant_and_enable("tg-chat", &[ExtensionPermission::UiTab]);

    let reg = ExtensionRegistry::discover(&ext_dir, &tmp.path().join("themes"), &mut state);
    let tg = reg
        .extensions
        .iter()
        .find(|e| e.manifest.id == "tg-chat")
        .unwrap();
    assert!(!tg.enabled, "escalated extension must be auto-disabled");
    assert!(tg.needs_reconsent);
    assert!(!state.is_enabled("tg-chat"));
}

#[test]
fn validate_extension_dir_reports_wcag_and_schema_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("low-theme");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("manifest.json"),
        r#"{
            "manifest_version": 1,
            "id": "low-theme",
            "name": "Low Theme",
            "tier": "declarative",
            "contributes": { "theme": "theme.json" }
        }"#,
    )
    .unwrap();
    std::fs::write(
        d.join("theme.json"),
        r##"{"schema_version":1,"id":"low-theme","name":"Low","palette":{"dark":{"bg_chat_canvas":"#222222","text_primary":"#333333"}}}"##,
    )
    .unwrap();

    let rep = validate_extension_dir(&d).expect("valid schema with warning");
    assert_eq!(rep.tier, ExtensionTier::Declarative);
    assert!(rep.warnings.iter().any(|w| w.contains("WCAG AA")));
}
