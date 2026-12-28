use std::time::Instant;
use zalo_rust::citilap_bridge::{DeskCacheScope, DeskLocalCacheStore, DeskMessage, DeskThread};

fn scope() -> DeskCacheScope {
    DeskCacheScope {
        origin: "https://bridge.example".into(),
        user_id: "fixture_sale".into(),
        grants_fingerprint: "source_a".into(),
    }
}

#[test]
fn p34_encrypted_corruption_expiry_swap_and_write_failure_are_cache_misses() {
    let dir = tempfile::tempdir().expect("temp");
    let store = DeskLocalCacheStore::new(dir.path().into());
    let scope = scope();
    let root = dir.path().join("scopes").join(scope.scope_dir_key());
    let snap = root.join("sync_snapshot.json");
    let thread = DeskThread {
        id: "c".into(),
        customer_name: "private-name".into(),
        ..Default::default()
    };
    store
        .save_sync_snapshot_scoped(&scope, 9, &[thread.clone()])
        .expect("save");
    store
        .save_thread_messages_scoped(
            &scope,
            &thread,
            &[DeskMessage {
                id: "m".into(),
                content_text: "private-message".into(),
                ..Default::default()
            }],
        )
        .expect("save messages");
    store.put_media_blob_scoped(&scope, "a", b"private-photo");
    let first_file = |name: &str| {
        root.join(name)
            .read_dir()
            .expect("dir")
            .next()
            .expect("file")
            .expect("entry")
            .path()
    };
    let media = first_file("media_blobs");
    let msgs = first_file("thread_messages");
    for path in [&snap, &media, &msgs] {
        let bytes = std::fs::read_to_string(path).expect("vault");
        assert!(bytes.contains("ctdozlite_vault_v"));
        assert!(!bytes.contains("private-"));
    }
    store.put_media_blob_scoped(&scope, "b", b"private-photo-b");
    let other = root
        .join("media_blobs")
        .read_dir()
        .expect("dir")
        .flatten()
        .map(|e| e.path())
        .find(|p| p != &media)
        .expect("other");
    std::fs::copy(other, &media).expect("swap");
    assert!(store.get_media_blob_scoped(&scope, "a").is_none());
    std::fs::write(&msgs, b"truncated").expect("corrupt");
    assert!(store.load_thread_messages_scoped(&scope, "c").is_none());
    std::fs::File::options()
        .write(true)
        .open(&snap)
        .expect("open")
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(60))
        .expect("expire");
    assert!(store.load_sync_snapshot_scoped(&scope).is_none());
    std::fs::write(&snap, b"{}").expect("legacy");
    assert!(store.load_sync_snapshot_scoped(&scope).is_none());
    assert!(!snap.exists());
    std::fs::create_dir(&snap).expect("obstruct");
    assert!(store.save_sync_snapshot_scoped(&scope, 10, &[]).is_err());
    assert_eq!(
        store.get_media_blob_scoped(&scope, "b").as_deref(),
        Some(&b"private-photo-b"[..])
    );
}

#[test]
fn p34_session_rotation_isolates_same_user_and_grants() {
    use zalo_rust::citilap_bridge::{DeskBootstrap, DeskCurrentUser};
    let mut boot = DeskBootstrap {
        ok: true,
        current_user: Some(DeskCurrentUser {
            user_id: "fixture_sale".into(),
            grants_fingerprint: "source_a".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let resolve =
        |b: &DeskBootstrap| DeskCacheScope::from_bootstrap("https://bridge.example", b).unwrap();
    let legacy = resolve(&boot);
    boot.cache_session = "session_a".into();
    let first = resolve(&boot);
    assert_ne!(legacy.scope_dir_key(), first.scope_dir_key());
    let dir = tempfile::tempdir().unwrap();
    let store = DeskLocalCacheStore::new(dir.path().into());
    store.put_media_blob_scoped(&first, "a", b"fixture");
    boot.cache_session = "session_b".into();
    assert!(store.get_media_blob_scoped(&resolve(&boot), "a").is_none());
    assert!(store.get_media_blob_scoped(&first, "a").is_some());
}

#[test]
fn p34_scoped_read_timings() {
    let dir = tempfile::tempdir().expect("temp");
    let store = DeskLocalCacheStore::new(dir.path().into());
    let scope = scope();
    let threads: Vec<_> = (0..60)
        .map(|i| DeskThread {
            id: format!("c{i}"),
            account_id: "source_a".into(),
            customer_name: format!("fixture-{i}"),
            ..Default::default()
        })
        .collect();
    let messages: Vec<_> = (0..80)
        .map(|i| DeskMessage {
            id: format!("m{i}"),
            content_text: "sample text ".repeat(10),
            ..Default::default()
        })
        .collect();
    store
        .save_sync_snapshot_scoped(&scope, 123, &threads)
        .expect("snapshot");
    store
        .save_thread_messages_scoped(&scope, &threads[0], &messages)
        .expect("messages");
    store.put_media_blob_scoped(&scope, "thumb", &[42; 32768]);
    for cold in [true, false] {
        let mut times = [Vec::new(), Vec::new(), Vec::new()];
        for _ in 0..100 {
            let reopened = DeskLocalCacheStore::new(dir.path().into());
            let reader = if cold { &reopened } else { &store };
            let start = Instant::now();
            assert_eq!(
                reader
                    .load_sync_snapshot_scoped(&scope)
                    .expect("list")
                    .threads
                    .len(),
                60
            );
            times[0].push(start.elapsed().as_micros());
            let start = Instant::now();
            assert_eq!(
                reader
                    .load_thread_messages_scoped(&scope, "c0")
                    .expect("msgs")
                    .messages
                    .len(),
                80
            );
            times[1].push(start.elapsed().as_micros());
            let start = Instant::now();
            assert_eq!(
                reader
                    .get_media_blob_scoped(&scope, "thumb")
                    .expect("thumb")
                    .len(),
                32768
            );
            times[2].push(start.elapsed().as_micros());
        }
        for (name, mut t) in ["list", "messages", "thumb"].into_iter().zip(times) {
            t.sort_unstable();
            println!(
                "reopen={cold} {name} us P50/P95/P99/max {}/{}/{}/{}",
                t[49], t[94], t[98], t[99]
            );
        }
    }
}
