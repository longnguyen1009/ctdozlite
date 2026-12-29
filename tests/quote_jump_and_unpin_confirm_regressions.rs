use std::path::PathBuf;
use zalo_rust::chat::Thread;
use zalo_rust::message_navigation::unique_reference_index;
use zalo_rust::store::{MessageStore, StoredMessage};

fn read_repo_file(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path).expect("source file should exist")
}

fn slice_between<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
    let start = src
        .find(start_marker)
        .unwrap_or_else(|| panic!("missing start marker: {start_marker}"));
    let rest = &src[start..];
    let end = rest
        .find(end_marker)
        .unwrap_or_else(|| panic!("missing end marker: {end_marker}"));
    &rest[..end]
}

#[test]
fn quote_block_is_full_area_clickable_without_selection_swallow_435() {
    let messages_src = read_repo_file("src/gui/messages.rs");
    let fn_body = slice_between(
        &messages_src,
        "pub(super) fn render_quote_block_with_media(",
        "pub(super) fn render_hover_reaction_bar(",
    );

    assert!(
        fn_body.matches(".selectable(false)").count() >= 2,
        "all child egui::Label widgets inside quote block must set .selectable(false)"
    );
    assert!(
        fn_body.contains("Sense::click()"),
        "quote block must attach a full-rect Sense::click() interaction"
    );
    assert!(
        fn_body.contains("CursorIcon::PointingHand"),
        "quote block must display PointingHand cursor on hover"
    );
    assert!(
        fn_body.contains("Bấm để đi tới tin nhắn gốc"),
        "quote block must show Vietnamese hover tooltip"
    );
    assert!(
        fn_body.contains("Click to jump to original message"),
        "quote block must show English hover tooltip when UiLang::En"
    );
    assert!(
        !fn_body.contains("has_text_selection") && !fn_body.contains("LabelSelectionState"),
        "quote block must not suppress clicks via global LabelSelectionState"
    );
    assert!(
        fn_body.contains("resp.clicked()")
            && fn_body.contains("BubbleAction::JumpToQuoted("),
        "quote block must trigger BubbleAction::JumpToQuoted directly from resp.clicked()"
    );
}

#[test]
fn jump_to_quoted_uses_sqlite_hydrate_fallback_435() {
    let workspace_src = read_repo_file("src/gui/workspace.rs");
    let jump_arm = slice_between(
        &workspace_src,
        "BubbleAction::JumpToQuoted(reference) => {",
        "BubbleAction::Forward => {",
    );

    assert!(
        jump_arm.contains("hydrate_thread_for_reference"),
        "JumpToQuoted must fall back to SQLite hydrate_thread_for_reference when RAM lacks target"
    );
    assert!(
        jump_arm.contains("render_limit_for_target"),
        "JumpToQuoted must widen chat_render_window via render_limit_for_target"
    );
}

#[test]
fn sqlite_hydrate_thread_for_reference_loads_older_target_by_msg_and_cli_id_435() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("quote_jump_435.db");
    let db_str = db_path.to_string_lossy();
    let mut store = MessageStore::open(db_str.as_ref()).expect("open store");

    let tid = "thread_quote_435";
    for i in 1..=60_i64 {
        let msg = StoredMessage {
            msg_id: format!("srv_{i}"),
            thread_id: tid.to_string(),
            sender_id: "u1".to_string(),
            sender_name: "Alice".to_string(),
            text: format!("Message number {i}"),
            msg_type: "text".to_string(),
            ts: 1_700_000_000_000 + i * 1_000,
            is_outgoing: false,
            raw_json: format!(r#"{{"cliMsgId":"cli_{i}","msgId":"srv_{i}"}}"#),
        };
        store.upsert_message(&msg).expect("upsert message");
    }

    let mut thread_by_msg = Thread {
        id: tid.to_string(),
        name: "Alice".to_string(),
        ..Default::default()
    };
    store
        .hydrate_single_thread(&mut thread_by_msg, 10)
        .expect("hydrate recent 10");
    assert_eq!(thread_by_msg.messages.len(), 10);
    assert!(
        unique_reference_index(&thread_by_msg.messages, "srv_5").is_none(),
        "older quoted target should not be in initial 10-message RAM window"
    );

    let hydrated = store
        .hydrate_thread_for_reference(&mut thread_by_msg, "srv_5", 10)
        .expect("hydrate by msg_id");
    assert!(hydrated, "existing older msg_id must hydrate from SQLite");
    assert!(
        unique_reference_index(&thread_by_msg.messages, "srv_5").is_some(),
        "target message must now be resolvable in RAM after SQLite hydration"
    );

    let mut thread_by_cli = Thread {
        id: tid.to_string(),
        name: "Alice".to_string(),
        ..Default::default()
    };
    store
        .hydrate_single_thread(&mut thread_by_cli, 10)
        .expect("hydrate recent 10");
    assert!(unique_reference_index(&thread_by_cli.messages, "cli_5").is_none());

    let hydrated_cli = store
        .hydrate_thread_for_reference(&mut thread_by_cli, "cli_5", 10)
        .expect("hydrate by cli_msg_id");
    assert!(hydrated_cli, "existing older cli_msg_id must hydrate from SQLite");
    assert!(
        unique_reference_index(&thread_by_cli.messages, "cli_5").is_some(),
        "target message looked up by cli_msg_id must be resolvable in RAM"
    );

    let missing = store
        .hydrate_thread_for_reference(&mut thread_by_cli, "does_not_exist_999", 10)
        .expect("missing lookup should not error");
    assert!(!missing, "absent reference must return false");
}

#[test]
fn unpin_all_three_paths_route_to_confirmation_modal_434() {
    let gui_src = read_repo_file("src/gui.rs");
    assert!(
        gui_src.contains("struct PendingUnpinAction"),
        "src/gui.rs must define PendingUnpinAction"
    );
    assert!(
        gui_src.contains("pending_unpin_confirm: Option<PendingUnpinAction>"),
        "ZaloGuiApp must hold pending_unpin_confirm"
    );
    assert!(
        gui_src.contains("self.render_unpin_confirm_modal(ctx, &pal);"),
        "src/gui.rs must wire render_unpin_confirm_modal into the render pass"
    );

    let workspace_src = read_repo_file("src/gui/workspace.rs");
    let banner_handler = slice_between(
        &workspace_src,
        "if let Some((uidx, msg_id, topic_id, banner_preview)) = unpin_banner_req {",
        "if let Some(upd) = self.update_info.clone() {",
    );
    assert!(
        banner_handler.contains("self.pending_unpin_confirm = Some(PendingUnpinAction"),
        "top pin banner X and expanded pin list X must route through pending_unpin_confirm"
    );
    assert!(
        !banner_handler.contains("WorkerCmd::PinMessage"),
        "banner unpin handler must not immediately dispatch WorkerCmd::PinMessage"
    );

    let toggle_pin_arm = slice_between(
        &workspace_src,
        "BubbleAction::TogglePin | BubbleAction::ToggleStar => {",
        "BubbleAction::EditMessage => {",
    );
    assert!(
        toggle_pin_arm.contains(".filter(|real| real.is_pinned)")
            && toggle_pin_arm.contains("self.pending_unpin_confirm = Some(pending)"),
        "right-click TogglePin on an already pinned message must route through pending_unpin_confirm"
    );

    let modals_src = read_repo_file("src/gui/modals.rs");
    let modal_fn = slice_between(
        &modals_src,
        "pub(super) fn render_unpin_confirm_modal(",
        "pub(super) fn render_excel_paste_modal(",
    );
    assert!(
        modal_fn.contains("egui::Order::Middle"),
        "unpin confirm modal backdrop must use egui::Order::Middle"
    );
    assert!(
        modal_fn.contains("egui::Order::Foreground"),
        "unpin confirm modal card must use egui::Order::Foreground"
    );
    assert!(
        modal_fn.contains("Key::Escape"),
        "unpin confirm modal must dismiss on Escape"
    );
    assert!(
        modal_fn.contains("\"Hủy\"") && modal_fn.contains("\"Bỏ ghim\""),
        "unpin confirm modal must render Hủy and Bỏ ghim buttons"
    );
    assert!(
        modal_fn.contains("WorkerCmd::PinMessage") && modal_fn.contains("pin: false"),
        "unpin confirm modal must execute WorkerCmd::PinMessage with pin: false on confirm"
    );
}
