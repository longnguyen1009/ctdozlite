//! Regression tests for #394: due reminders must not be deleted on claim,
//! snoozing must reschedule them cleanly, and "Xem ngay" must preserve a
//! reminder when the target message has not been loaded yet.

use zalo_rust::gui::apply_reminder_jump_outcome;
use zalo_rust::store::MessageStore;

#[test]
fn claiming_due_reminders_fires_once_without_deleting_from_sqlite() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory db");
    let now = 1_700_000_000_i64;
    let r1 = store
        .add_reminder("thread_a", "msg_1", now + 60, "Gọi lại khách hàng", now)
        .expect("add reminder 1");
    let r2 = store
        .add_reminder("thread_b", "msg_2", now + 60, "Gửi báo giá", now)
        .expect("add reminder 2");

    let due = store.claim_due_reminders(now + 60);
    assert_eq!(due.len(), 2, "both due reminders must be claimed together");
    assert_eq!(due[0].id, r1.id);
    assert_eq!(due[1].id, r2.id);

    let second_claim = store.claim_due_reminders(now + 120);
    assert!(
        second_claim.is_empty(),
        "already-notified reminders must not fire a second time"
    );

    let persisted = store.list_reminders();
    assert_eq!(
        persisted.len(),
        2,
        "claiming due reminders must keep them in SQLite so 'Để sau' never loses them"
    );
}

#[test]
fn snoozing_due_reminders_reschedules_and_retriggers_at_new_due_time() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory db");
    let now = 1_700_000_000_i64;
    let r1 = store
        .add_reminder("thread_a", "msg_1", now + 60, "Việc 1", now)
        .expect("add reminder 1");
    let r2 = store
        .add_reminder("thread_b", "msg_2", now + 60, "Việc 2", now)
        .expect("add reminder 2");

    let due = store.claim_due_reminders(now + 60);
    assert_eq!(due.len(), 2);

    let snooze_until = now + 960;
    let updated = store
        .snooze_reminders(&[r1.id, r2.id], snooze_until)
        .expect("snooze reminders");
    assert_eq!(updated, 2);

    assert!(
        store.claim_due_reminders(snooze_until - 1).is_empty(),
        "snoozed reminders must not fire before the new due_at"
    );
    let refired = store.claim_due_reminders(snooze_until);
    assert_eq!(
        refired.len(),
        2,
        "snoozed reminders must fire again once the new due_at arrives"
    );
}

#[test]
fn jump_outcome_keeps_unloaded_reminder_and_completes_loaded_one() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory db");
    let now = 1_700_000_000_i64;
    store
        .add_reminder("thread_a", "msg_old", now + 60, "Tin cũ chưa tải", now)
        .expect("add reminder 1");
    store
        .add_reminder("thread_b", "msg_ready", now + 60, "Tin đã tải", now)
        .expect("add reminder 2");

    let mut pending = store.claim_due_reminders(now + 60);
    assert_eq!(pending.len(), 2);

    // Target message not loaded yet -> must stay in pending for retry.
    let jumped_missing = apply_reminder_jump_outcome(&mut pending, "thread_a", "msg_old", false);
    assert!(!jumped_missing);
    assert_eq!(
        pending.len(),
        2,
        "unloaded target message must keep the reminder in pending so user can retry"
    );

    // Target message loaded -> remove only the jumped item and keep the second.
    let jumped_ok = apply_reminder_jump_outcome(&mut pending, "thread_a", "msg_old", true);
    assert!(jumped_ok);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].msg_id, "msg_ready");

    let completed = store
        .complete_due_reminder_target("thread_a", "msg_old")
        .expect("complete due reminder");
    assert_eq!(completed, 1);
    let remaining = store.list_reminders();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].msg_id, "msg_ready");
}
