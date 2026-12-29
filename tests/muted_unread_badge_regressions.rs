use std::collections::HashMap;
use zalo_rust::chat::Thread;
use zalo_rust::unread::{global_unread_badge_total, thread_global_unread_contribution};

fn make_thread(id: &str, is_group: bool, muted: bool) -> Thread {
    let mut t = Thread {
        id: id.to_string(),
        name: format!("Thread {id}"),
        is_group,
        ..Default::default()
    };
    t.presentation.muted = muted;
    t.unread.muted = muted;
    t
}

#[test]
fn muted_groups_are_excluded_from_global_unread_badge_total() {
    let unmuted_dm = make_thread("10001", false, false);
    let muted_group_a = make_thread("g20001", true, true);
    let muted_group_b = make_thread("g20002", true, false);
    let threads = vec![unmuted_dm, muted_group_a, muted_group_b];

    let mut unread_counts = HashMap::new();
    unread_counts.insert("10001".to_string(), 2);
    unread_counts.insert("g20001".to_string(), 10);
    unread_counts.insert("g20002".to_string(), 21);

    let mut muted_threads = HashMap::new();
    muted_threads.insert("g20002".to_string(), -1);

    let total = global_unread_badge_total(&threads, &unread_counts, &muted_threads, 1_700_000_000);
    assert_eq!(total, 2);
}

#[test]
fn muted_group_counts_only_unread_mentions_toward_global_badge() {
    let mut muted_group = make_thread("g30001", true, true);
    muted_group.unread.mention_ids.insert("9001".to_string());
    let threads = vec![muted_group];

    let mut unread_counts = HashMap::new();
    unread_counts.insert("g30001".to_string(), 12);

    let mut muted_threads = HashMap::new();
    muted_threads.insert("g30001".to_string(), -1);

    let total = global_unread_badge_total(&threads, &unread_counts, &muted_threads, 1_700_000_000);
    assert_eq!(total, 1);

    unread_counts.insert("g30001".to_string(), 0);
    assert_eq!(
        global_unread_badge_total(&threads, &unread_counts, &muted_threads, 1_700_000_000),
        0
    );
}

#[test]
fn expired_timed_mute_resumes_counting_toward_global_badge() {
    let mut timed_group = make_thread("g40001", true, true);
    timed_group.unread.muted_until = Some(1_700_000_100);
    let threads = vec![timed_group];

    let mut unread_counts = HashMap::new();
    unread_counts.insert("g40001".to_string(), 5);

    let mut muted_threads = HashMap::new();
    muted_threads.insert("g40001".to_string(), 1_700_000_100);

    assert_eq!(
        global_unread_badge_total(&threads, &unread_counts, &muted_threads, 1_700_000_050),
        0
    );
    assert_eq!(
        global_unread_badge_total(&threads, &unread_counts, &muted_threads, 1_700_000_200),
        5
    );
}

#[test]
fn unloaded_muted_thread_is_still_excluded_from_global_badge() {
    let threads: Vec<Thread> = Vec::new();
    let mut unread_counts = HashMap::new();
    unread_counts.insert("g50001".to_string(), 7);
    unread_counts.insert("60001".to_string(), 3);

    let mut muted_threads = HashMap::new();
    muted_threads.insert("g50001".to_string(), -1);

    assert_eq!(
        global_unread_badge_total(&threads, &unread_counts, &muted_threads, 1_700_000_000),
        3
    );
    let unmuted = make_thread("60001", false, false);
    assert_eq!(
        thread_global_unread_contribution(&unmuted, 3, &muted_threads, 1_700_000_000),
        3
    );
}
