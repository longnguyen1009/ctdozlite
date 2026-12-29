//! Regression tests for #386: editing Alice's scheduled message while Bob's
//! chat is open must display Alice as the recipient and keep Bob's composer
//! draft untouched.

use zalo_rust::gui::resolve_schedule_modal_target;
use zalo_rust::scheduler::ScheduledMessage;

fn make_scheduled(id: i64, thread_id: &str, thread_name: &str, is_group: bool) -> ScheduledMessage {
    ScheduledMessage {
        id,
        thread_id: thread_id.to_string(),
        thread_name: thread_name.to_string(),
        is_group,
        text: "Day one".to_string(),
        deliver_at: 1_700_003_600,
        status: "pending".to_string(),
        error_msg: String::new(),
        created_at: 1_700_000_000,
    }
}

#[test]
fn editing_alice_schedule_from_bob_chat_shows_alice_as_recipient() {
    let items = vec![
        make_scheduled(1, "alice_id", "Alice", false),
        make_scheduled(2, "team_grp", "Team Alpha", true),
    ];
    let bob = ("bob_id".to_string(), "Bob".to_string(), false);

    let target = resolve_schedule_modal_target(Some(1), &items, Some(&bob));
    assert_eq!(
        target,
        Some(("alice_id".to_string(), "Alice".to_string(), false)),
        "editing Alice's schedule must show Alice, not the currently open Bob chat"
    );

    let grp_target = resolve_schedule_modal_target(Some(2), &items, Some(&bob));
    assert_eq!(
        grp_target,
        Some(("team_grp".to_string(), "Team Alpha".to_string(), true)),
        "editing a group schedule must preserve group target & flag"
    );
}

#[test]
fn creating_new_schedule_uses_current_open_chat_as_recipient() {
    let items = vec![make_scheduled(1, "alice_id", "Alice", false)];
    let bob = ("bob_id".to_string(), "Bob".to_string(), false);

    let target = resolve_schedule_modal_target(None, &items, Some(&bob));
    assert_eq!(
        target,
        Some(("bob_id".to_string(), "Bob".to_string(), false))
    );
}

#[test]
fn schedule_modal_editor_is_isolated_from_chat_input_message() {
    let modals_src = include_str!("../src/gui/modals.rs");
    let start = modals_src
        .find("pub(super) fn render_schedule_modal(")
        .expect("render_schedule_modal must exist");
    let end = modals_src[start..]
        .find("pub(super) fn render_edit_history_modal(")
        .map(|off| start + off)
        .expect("render_edit_history_modal must follow");
    let body = &modals_src[start..end];

    assert!(
        body.contains("TextEdit::multiline(&mut self.schedule_draft_text)"),
        "schedule modal TextEdit must bind to isolated schedule_draft_text"
    );
    assert!(
        !body.contains("TextEdit::multiline(&mut self.input_message)"),
        "schedule modal must never bind directly to chat composer input_message"
    );
    assert!(
        !body.contains("self.input_message = item.text"),
        "clicking Edit on a scheduled message must never overwrite chat composer input_message"
    );
}
