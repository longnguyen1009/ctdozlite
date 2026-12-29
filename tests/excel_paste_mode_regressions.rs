//! Regression tests for `excel_paste_mode` handling when clipboard contains
//! both tabular text and a bitmap image (#401).

use zalo_rust::gui::{
    insert_text_replacing_selection, resolve_excel_paste_action, ExcelPasteAction,
};

#[test]
fn issue401_dual_clipboard_respects_all_three_excel_paste_modes() {
    assert_eq!(
        resolve_excel_paste_action("text", true, true),
        ExcelPasteAction::PasteText,
        "mode 'text' must paste tabular text instead of attaching clipboard image"
    );
    assert_eq!(
        resolve_excel_paste_action("ask", true, true),
        ExcelPasteAction::AskUser,
        "mode 'ask' must prompt the user instead of auto-attaching clipboard image"
    );
    assert_eq!(
        resolve_excel_paste_action("image", true, true),
        ExcelPasteAction::AttachImage,
        "mode 'image' must attach clipboard image"
    );
}

#[test]
fn issue401_dual_clipboard_trims_mode_and_falls_back_to_image() {
    assert_eq!(
        resolve_excel_paste_action(" text ", true, true),
        ExcelPasteAction::PasteText
    );
    assert_eq!(
        resolve_excel_paste_action(" ask\n", true, true),
        ExcelPasteAction::AskUser
    );
    assert_eq!(
        resolve_excel_paste_action("unknown_mode", true, true),
        ExcelPasteAction::AttachImage
    );
}

#[test]
fn issue401_image_only_clipboard_always_attaches_image_regardless_of_mode() {
    for mode in ["image", "text", "ask", ""] {
        assert_eq!(
            resolve_excel_paste_action(mode, false, true),
            ExcelPasteAction::AttachImage,
            "image-only clipboard must always attach image for mode={mode:?}"
        );
    }
}

#[test]
fn issue401_text_only_and_empty_clipboard_preserve_plain_text_paste() {
    for mode in ["image", "text", "ask"] {
        assert_eq!(
            resolve_excel_paste_action(mode, true, false),
            ExcelPasteAction::PasteText,
            "text-only clipboard must preserve plain-text paste for mode={mode:?}"
        );
        assert_eq!(
            resolve_excel_paste_action(mode, false, false),
            ExcelPasteAction::PasteText,
            "empty clipboard must not attach image for mode={mode:?}"
        );
    }
}

#[test]
fn issue401_insert_text_normalizes_excel_crlf_into_empty_composer() {
    let mut composer = String::new();
    let next = insert_text_replacing_selection(&mut composer, None, "A\tB\r\n1\t2");
    assert_eq!(composer, "A\tB\n1\t2");
    assert_eq!(next, 7);
}

#[test]
fn issue401_insert_text_replaces_forward_backward_and_clamped_selections() {
    let mut forward = String::from("Bảng: [x] xong");
    let next = insert_text_replacing_selection(&mut forward, Some((6, 9)), "A\tB\n1\t2");
    assert_eq!(forward, "Bảng: A\tB\n1\t2 xong");
    assert_eq!(next, 13);

    let mut backward = String::from("Bảng: [x] xong");
    let next = insert_text_replacing_selection(&mut backward, Some((9, 6)), "A\tB\r1\t2");
    assert_eq!(backward, "Bảng: A\tB\n1\t2 xong");
    assert_eq!(next, 13);

    let mut clamped = String::from("Hi");
    let next = insert_text_replacing_selection(&mut clamped, Some((1, 99)), "!");
    assert_eq!(clamped, "H!");
    assert_eq!(next, 2);
}
