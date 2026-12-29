use zalo_rust::screenshot_ipc::{
    encode_result, encode_show, parse_command, parse_result, HelperCommand, HelperResultKind,
    MAX_HELPER_IMAGE_BYTES,
};

#[test]
fn show_command_round_trips_valid_zoom() {
    let line = encode_show(1.25).expect("valid zoom");
    assert_eq!(
        parse_command(&line),
        Some(HelperCommand::Show { zoom: 1.25 })
    );
    assert_eq!(parse_command("  QUIT \r\n"), Some(HelperCommand::Quit));
}

#[test]
fn malformed_commands_are_rejected() {
    for line in [
        "",
        "SHOW",
        "SHOW nope",
        "SHOW 0",
        "SHOW -1",
        "SHOW NaN",
        "SHOW inf",
        "SHOW 9",
        "show 1.0",
        "QUIT now",
    ] {
        assert_eq!(parse_command(line), None, "line: {line:?}");
    }
    assert_eq!(encode_show(f32::NAN), None);
    assert_eq!(encode_show(0.0), None);
}

#[test]
fn result_headers_carry_bounded_png_lengths() {
    let line = encode_result(HelperResultKind::Copy, 42).expect("valid header");
    assert_eq!(
        parse_result(&line),
        Some((HelperResultKind::Copy, 42))
    );
    let line = encode_result(HelperResultKind::Attach, 7).expect("valid header");
    assert_eq!(
        parse_result(line.trim()),
        Some((HelperResultKind::Attach, 7))
    );
    assert_eq!(
        parse_result("RESULT CANCEL 0"),
        Some((HelperResultKind::Cancel, 0))
    );
    assert_eq!(
        parse_result("RESULT ERROR 0"),
        Some((HelperResultKind::Error, 0))
    );
}

#[test]
fn helper_image_limit_stays_bounded() {
    // Regression for PR #362 review: the helper IPC cap must not allow a
    // hundreds-of-MiB allocation from a length header alone.
    assert!(MAX_HELPER_IMAGE_BYTES <= 64 * 1024 * 1024);
}

#[test]
fn result_headers_reject_invalid_lengths() {
    assert_eq!(encode_result(HelperResultKind::Copy, 0), None);
    assert_eq!(
        encode_result(HelperResultKind::Copy, MAX_HELPER_IMAGE_BYTES + 1),
        None
    );
    assert_eq!(encode_result(HelperResultKind::Cancel, 1), None);
    assert_eq!(parse_result("RESULT COPY 0"), None);
    assert_eq!(parse_result("RESULT COPY 9999999999"), None);
    assert_eq!(parse_result("RESULT CANCEL 1"), None);
    assert_eq!(parse_result("RESULT OTHER 0"), None);
    assert_eq!(parse_result("RESULT COPY"), None);
    assert_eq!(parse_result("RESULT COPY 2 extra"), None);
    assert_eq!(parse_result("OK"), None);
}
