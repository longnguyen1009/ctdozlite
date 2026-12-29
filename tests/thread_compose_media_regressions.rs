//! Switching conversations must not send another chat's pending image or voice note.

use std::collections::HashMap;

use zalo_rust::gui::{
    attachment_batch_still_acceptable, attachment_batch_targets_open_thread,
    migrate_parked_thread_key, park_thread_attachments, resolve_renamed_thread_id,
    restore_thread_attachments, screenshot_attach_origin, selected_index_after_removal,
    voice_send_thread, voice_switch_index, voice_thread_switch, VoiceThreadSwitch,
};

#[test]
fn switching_away_parks_pending_files_and_restores_them_on_return() {
    let mut parked: HashMap<String, Vec<&str>> = HashMap::new();
    let mut open = vec!["anh-a.png"];

    park_thread_attachments(&mut parked, "chat-a", &mut open);
    assert!(
        open.is_empty(),
        "chat B must not show chat A's pending image"
    );

    open = restore_thread_attachments(&mut parked, "chat-b");
    assert!(
        open.is_empty(),
        "chat B starts with an empty attachment queue"
    );

    park_thread_attachments(&mut parked, "chat-b", &mut open);
    open = restore_thread_attachments(&mut parked, "chat-a");
    assert_eq!(open, vec!["anh-a.png"]);
}

#[test]
fn a_file_that_finishes_after_the_switch_stays_with_the_original_chat() {
    assert!(attachment_batch_targets_open_thread("chat-a", "chat-a"));
    assert!(
        !attachment_batch_targets_open_thread("chat-a", "chat-b"),
        "a preview finished for chat A must not join chat B's composer"
    );
    assert!(!attachment_batch_targets_open_thread("", "chat-b"));
}

#[test]
fn leaving_a_chat_while_recording_asks_before_the_switch() {
    assert_eq!(
        voice_thread_switch(true, "chat-a", "chat-b"),
        VoiceThreadSwitch::Confirm
    );
    assert_eq!(
        voice_thread_switch(true, "chat-a", "chat-a"),
        VoiceThreadSwitch::Proceed
    );
    assert_eq!(
        voice_thread_switch(false, "chat-a", "chat-b"),
        VoiceThreadSwitch::Proceed
    );
}

#[test]
fn a_voice_note_keeps_the_thread_where_recording_started() {
    assert_eq!(voice_send_thread(Some("chat-a"), "chat-b"), "chat-a");
    assert_eq!(voice_send_thread(None, "chat-b"), "chat-b");
    assert_eq!(voice_send_thread(Some(""), "chat-b"), "chat-b");
}

#[test]
fn a_finished_batch_is_dropped_after_logout_lock_switch_or_a_missing_thread() {
    assert!(attachment_batch_still_acceptable(
        true, false, false, "chat-a", true
    ));
    assert!(!attachment_batch_still_acceptable(
        false, false, false, "chat-a", true
    ));
    assert!(!attachment_batch_still_acceptable(
        true, true, false, "chat-a", true
    ));
    assert!(!attachment_batch_still_acceptable(
        true, false, true, "chat-a", true
    ));
    assert!(!attachment_batch_still_acceptable(
        true, false, false, "", true
    ));
    assert!(!attachment_batch_still_acceptable(
        true, false, false, "chat-a", false
    ));
}

#[test]
fn a_screenshot_without_a_remembered_thread_does_not_use_the_open_chat() {
    assert_eq!(screenshot_attach_origin(Some("chat-a")), Some("chat-a"));
    assert_eq!(screenshot_attach_origin(None), None);
    assert_eq!(screenshot_attach_origin(Some("")), None);
}

#[test]
fn confirming_a_voice_switch_follows_the_thread_id_after_the_list_moves() {
    let threads = vec![
        "chat-a".to_string(),
        "chat-d".to_string(),
        "chat-b".to_string(),
        "chat-c".to_string(),
    ];
    assert_eq!(voice_switch_index(&threads, "chat-b"), Some(2));
    let after_delete = vec![
        "chat-a".to_string(),
        "chat-b".to_string(),
        "chat-c".to_string(),
    ];
    assert_eq!(
        voice_switch_index(&after_delete, "chat-b"),
        Some(1),
        "index 2 now names chat C, so the prompt must follow chat B's id"
    );
    let without_destination = vec!["chat-a".to_string(), "chat-c".to_string()];
    assert_eq!(voice_switch_index(&without_destination, "chat-b"), None);
}

#[test]
fn removing_an_earlier_thread_keeps_the_selected_chat() {
    let remaining = vec!["chat-a".to_string(), "chat-b".to_string()];
    assert_eq!(
        selected_index_after_removal(&remaining, "chat-a", 1),
        0,
        "deleting the chat above A must not leave A's files on chat B"
    );
    assert_eq!(selected_index_after_removal(&remaining, "chat-x", 0), 0);
}

#[test]
fn a_changed_thread_id_keeps_the_parked_files() {
    let mut parked = HashMap::new();
    park_thread_attachments(&mut parked, "chat-a", &mut vec!["anh-a.png"]);
    migrate_parked_thread_key(&mut parked, "chat-a", "chat-a-new");
    assert_eq!(
        restore_thread_attachments(&mut parked, "chat-a-new"),
        vec!["anh-a.png"]
    );
    assert!(restore_thread_attachments(&mut parked, "chat-a").is_empty());
}

#[test]
fn a_finish_that_started_before_the_id_changed_still_finds_the_chat() {
    let mut renames = HashMap::new();
    renames.insert("chat-a".to_string(), "chat-a-new".to_string());
    let listed = vec!["chat-a-new".to_string(), "chat-b".to_string()];
    assert_eq!(
        resolve_renamed_thread_id(&listed, &renames, "chat-a"),
        "chat-a-new"
    );
    let still_listed = vec!["chat-a".to_string(), "chat-b".to_string()];
    assert_eq!(
        resolve_renamed_thread_id(&still_listed, &renames, "chat-a"),
        "chat-a",
        "an id that is still listed must not be rewritten"
    );
    assert_eq!(
        resolve_renamed_thread_id(&listed, &renames, "chat-gone"),
        "chat-gone"
    );
}
