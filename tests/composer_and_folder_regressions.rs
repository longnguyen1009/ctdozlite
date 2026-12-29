//! Regression tests for composer hotkeys/newline selection replacement (#398)
//! and Chat Folder entry points when no folders exist yet (#399).

use eframe::egui::{self, Event, Key, Modifiers};
use zalo_rust::gui::{
    compute_chat_folder_entry_layout, insert_newline_replacing_selection,
    is_rtf_toggle_hotkey_pressed, is_screenshot_hotkey_pressed, ChatFolderEntryLayout,
};

fn probe_hotkeys(key: Key, modifiers: Modifiers) -> (bool, bool) {
    let mut input = egui::InputState::default();
    input.modifiers = modifiers;
    input.events.push(Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    });
    (
        is_screenshot_hotkey_pressed(&input),
        is_rtf_toggle_hotkey_pressed(&input),
    )
}

#[test]
fn issue398_ctrl_shift_x_toggles_rtf_without_triggering_screenshot() {
    let ctrl_shift = Modifiers {
        ctrl: true,
        shift: true,
        ..Default::default()
    };
    let (screenshot, rtf) = probe_hotkeys(Key::X, ctrl_shift);
    assert!(!screenshot, "Ctrl+Shift+X must not trigger screenshot capture");
    assert!(rtf, "Ctrl+Shift+X must toggle the RTF formatting bar");

    let cmd_shift = Modifiers {
        command: true,
        mac_cmd: true,
        shift: true,
        ..Default::default()
    };
    let (screenshot_cmd, rtf_cmd) = probe_hotkeys(Key::X, cmd_shift);
    assert!(!screenshot_cmd, "Cmd+Shift+X must not trigger screenshot capture");
    assert!(rtf_cmd, "Cmd+Shift+X must toggle the RTF formatting bar");
}

#[test]
fn issue398_screenshot_hotkeys_still_work_without_toggling_rtf() {
    let alt_only = Modifiers {
        alt: true,
        ..Default::default()
    };
    let (screenshot_alt, rtf_alt) = probe_hotkeys(Key::A, alt_only);
    assert!(screenshot_alt, "Alt+A must trigger screenshot capture");
    assert!(!rtf_alt, "Alt+A must not toggle the RTF formatting bar");

    let ctrl_shift = Modifiers {
        ctrl: true,
        shift: true,
        ..Default::default()
    };
    let (screenshot_ctrl_a, rtf_ctrl_a) = probe_hotkeys(Key::A, ctrl_shift);
    assert!(screenshot_ctrl_a, "Ctrl+Shift+A must trigger screenshot capture");
    assert!(!rtf_ctrl_a, "Ctrl+Shift+A must not toggle the RTF formatting bar");
}

#[test]
fn issue398_newline_replaces_forward_and_backward_selection() {
    let mut forward_all = String::from("Hello");
    let next = insert_newline_replacing_selection(&mut forward_all, Some((0, 5)));
    assert_eq!(forward_all, "\n");
    assert_eq!(next, 1);

    let mut backward_all = String::from("Hello");
    let next = insert_newline_replacing_selection(&mut backward_all, Some((5, 0)));
    assert_eq!(backward_all, "\n");
    assert_eq!(next, 1);

    let mut partial_utf8 = String::from("Xin chào 👋");
    let next = insert_newline_replacing_selection(&mut partial_utf8, Some((4, 8)));
    assert_eq!(partial_utf8, "Xin \n 👋");
    assert_eq!(next, 5);

    let mut backward_utf8 = String::from("Xin chào 👋");
    let next = insert_newline_replacing_selection(&mut backward_utf8, Some((8, 4)));
    assert_eq!(backward_utf8, "Xin \n 👋");
    assert_eq!(next, 5);
}

#[test]
fn issue398_newline_inserts_at_collapsed_cursor_and_clamps_bounds() {
    let mut mid = String::from("Hello");
    let next = insert_newline_replacing_selection(&mut mid, Some((2, 2)));
    assert_eq!(mid, "He\nllo");
    assert_eq!(next, 3);

    let mut start = String::from("Hello");
    let next = insert_newline_replacing_selection(&mut start, Some((0, 0)));
    assert_eq!(start, "\nHello");
    assert_eq!(next, 1);

    let mut end = String::from("Hello");
    let next = insert_newline_replacing_selection(&mut end, None);
    assert_eq!(end, "Hello\n");
    assert_eq!(next, 6);

    let mut clamped = String::from("Hi");
    let next = insert_newline_replacing_selection(&mut clamped, Some((99, 1)));
    assert_eq!(clamped, "H\n");
    assert_eq!(next, 2);
}

#[test]
fn issue399_chat_folder_entry_layout_always_exposes_manage_entry() {
    let empty = compute_chat_folder_entry_layout(0);
    assert_eq!(
        empty,
        ChatFolderEntryLayout {
            show_folder_tab_row: false,
            show_inline_manage_button: true,
            has_sidebar_manage_entry: true,
        }
    );

    let single = compute_chat_folder_entry_layout(1);
    assert_eq!(
        single,
        ChatFolderEntryLayout {
            show_folder_tab_row: true,
            show_inline_manage_button: false,
            has_sidebar_manage_entry: true,
        }
    );

    let after_deleting_last = compute_chat_folder_entry_layout(0);
    assert!(
        after_deleting_last.show_inline_manage_button && after_deleting_last.has_sidebar_manage_entry,
        "Deleting the last folder must restore the inline folder-manage entry"
    );
}

#[test]
fn issue399_workspace_context_menu_allows_opening_folder_modal_when_empty() {
    let workspace_src = include_str!("../src/gui/workspace.rs");
    assert!(
        workspace_src.contains("ThreadCtxAction::OpenFolderModal"),
        "Thread context menu must be able to open the Chat Folders modal"
    );
    assert!(
        workspace_src.contains("if self.settings.chat_folders.is_empty()"),
        "Thread context menu must provide a folder creation/management entry when chat_folders is empty"
    );
    assert!(
        !workspace_src.contains("i.modifiers.shift && i.key_pressed(Key::X)\n                            });"),
        "Stale Ctrl/Cmd+Shift+X screenshot trigger must stay removed"
    );
}
