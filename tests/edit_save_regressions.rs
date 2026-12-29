//! Saving a message edit without changing the text must not send a duplicate message (#385).

use zalo_rust::gui::{edit_save_action, EditSaveAction};

const THREAD: &str = "thread-1";
const ORIGINAL: &str = "Hẹn lúc 9 giờ";

#[test]
fn saving_the_original_text_sends_nothing() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, ORIGINAL),
        EditSaveAction::Unchanged
    );
}

#[test]
fn surrounding_whitespace_alone_is_not_an_edit() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, "  Hẹn lúc 9 giờ\n"),
        EditSaveAction::Unchanged
    );
    assert_eq!(
        edit_save_action(THREAD, "Hẹn lúc 9 giờ \n", THREAD, ORIGINAL),
        EditSaveAction::Unchanged
    );
}

#[test]
fn empty_text_sends_nothing() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, " \n"),
        EditSaveAction::Unchanged
    );
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, "thread-2", ""),
        EditSaveAction::Unchanged
    );
}

#[test]
fn changed_text_commits_the_edit() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, THREAD, "Hẹn lúc 10 giờ"),
        EditSaveAction::Commit
    );
}

#[test]
fn an_edit_from_another_thread_sends_a_new_message() {
    assert_eq!(
        edit_save_action(THREAD, ORIGINAL, "thread-2", ORIGINAL),
        EditSaveAction::SendNew
    );
}
