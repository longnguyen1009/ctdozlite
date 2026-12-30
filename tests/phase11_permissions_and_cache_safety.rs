//! Phase 11 regression tests: Scoped disk/memory cache, no preauth reads,
//! principal/origin/grants switching, delayed response ignoring, 401/403 & takeover conflict UI.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zalo_rust::citilap_bridge::{
    BridgeConfig, DeskBootstrap, DeskCacheScope, DeskCurrentUser, DeskEvent, DeskLocalCacheStore,
    DeskMessage, DeskThread, DeskThreadsResponse, DeskWhoCounts, LoadedDeskSettings,
};
use zalo_rust::citilap_bridge::DeskCmd;
use zalo_rust::gui::DeskNativeZaloTestHarness;

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("{prefix}_{pid}_{seq}"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn make_user(uid: &str, role: &str, accounts: &[&str], fp: &str) -> DeskCurrentUser {
    let mut perms = HashMap::new();
    perms.insert("view".to_string(), true);
    perms.insert("send".to_string(), true);
    DeskCurrentUser {
        user_id: uid.to_string(),
        username: uid.to_string(),
        display_name: format!("User {uid}"),
        role: role.to_string(),
        is_master_token: false,
        availability_status: "ONLINE".to_string(),
        allowed_account_ids: accounts.iter().map(|s| s.to_string()).collect(),
        account_scope_mode: "EXPLICIT".to_string(),
        permissions: perms,
        policy_version: 1,
        grants_fingerprint: fp.to_string(),
    }
}

#[test]
fn scoped_disk_cache_isolates_origin_principal_and_grants_and_clears_only_affected_scope() {
    let dir = unique_temp_dir("citilap_p11_cache_scope");
    let store = DeskLocalCacheStore::new(dir.clone());

    let user_a = make_user("usr_a", "SALE", &["acc_a"], "fp_a_v1");
    let user_a_v2 = make_user("usr_a", "SALE", &["acc_a"], "fp_a_v2");
    let user_b = make_user("usr_b", "SALE", &["acc_b"], "fp_b_v1");

    let scope_a = DeskCacheScope::from_validated("https://desk.citilap.vn", &user_a)
        .expect("valid scope A");
    let scope_a_v2 = DeskCacheScope::from_validated("https://desk.citilap.vn", &user_a_v2)
        .expect("valid scope A v2");
    let scope_b = DeskCacheScope::from_validated("https://desk.citilap.vn", &user_b)
        .expect("valid scope B");
    let scope_other_origin = DeskCacheScope::from_validated("https://other.citilap.vn", &user_a)
        .expect("valid scope other origin");

    let thread_a = DeskThread {
        id: "conv_a".to_string(),
        customer_name: "Khách A".to_string(),
        account_id: "acc_a".to_string(),
        ..Default::default()
    };
    let thread_b = DeskThread {
        id: "conv_b".to_string(),
        customer_name: "Khách B".to_string(),
        account_id: "acc_b".to_string(),
        ..Default::default()
    };
    let msg_a = DeskMessage {
        id: "msg_a_1".to_string(),
        content_text: "Tin riêng A".to_string(),
        ..Default::default()
    };

    store
        .save_sync_snapshot_scoped(&scope_a, 10, &[thread_a.clone()])
        .expect("save A snapshot");
    store
        .save_thread_messages_scoped(&scope_a, &thread_a, &[msg_a])
        .expect("save A messages");
    store.put_media_blob_scoped(&scope_a, "/api/desk/v1/media/med_a/bytes", b"PNG_A");

    store
        .save_sync_snapshot_scoped(&scope_b, 20, &[thread_b.clone()])
        .expect("save B snapshot");
    store.put_media_blob_scoped(&scope_b, "/api/desk/v1/media/med_b/bytes", b"PNG_B");

    // Scope A reads its own data, NEVER leaks to B, v2 grants, or other origin
    assert!(store.load_sync_snapshot_scoped(&scope_a).is_some());
    assert!(store.load_thread_messages_scoped(&scope_a, "conv_a").is_some());
    assert_eq!(
        store.get_media_blob_scoped(&scope_a, "/api/desk/v1/media/med_a/bytes").as_deref(),
        Some(b"PNG_A".as_slice())
    );
    assert!(store.load_sync_snapshot_scoped(&scope_a_v2).is_none());
    assert!(store.load_sync_snapshot_scoped(&scope_other_origin).is_none());
    assert!(store.load_thread_messages_scoped(&scope_b, "conv_a").is_none());
    assert!(store
        .get_media_blob_scoped(&scope_b, "/api/desk/v1/media/med_a/bytes")
        .is_none());

    // Clearing scope A deletes ONLY scope A and preserves scope B completely
    store.clear_scope(&scope_a);
    assert!(store.load_sync_snapshot_scoped(&scope_a).is_none());
    assert!(store.load_thread_messages_scoped(&scope_a, "conv_a").is_none());
    assert!(store
        .get_media_blob_scoped(&scope_a, "/api/desk/v1/media/med_a/bytes")
        .is_none());
    assert!(store.load_sync_snapshot_scoped(&scope_b).is_some());
    assert_eq!(
        store.get_media_blob_scoped(&scope_b, "/api/desk/v1/media/med_b/bytes").as_deref(),
        Some(b"PNG_B".as_slice())
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_preauth_cache_read_principal_switch_clears_drafts_late_responses_ignored_and_401_403_denials_in_vietnamese() {
    let dir = unique_temp_dir("citilap_p11_harness");
    let store = DeskLocalCacheStore::new(dir.clone());
    let origin = "http://127.0.0.1:8080";
    let user_a = make_user("usr_a", "SALE", &["acc_a"], "fp_a_v1");
    let user_b = make_user("usr_b", "SALE", &["acc_b"], "fp_b_v1");
    let scope_a = DeskCacheScope::from_validated(origin, &user_a).expect("scope A");
    let scope_b = DeskCacheScope::from_validated(origin, &user_b).expect("scope B");

    // Pre-populate disk cache for User A and User B
    let thread_a = DeskThread {
        id: "conv_a".to_string(),
        customer_name: "Khách A".to_string(),
        account_id: "acc_a".to_string(),
        ..Default::default()
    };
    let thread_b = DeskThread {
        id: "conv_b".to_string(),
        customer_name: "Khách B".to_string(),
        account_id: "acc_b".to_string(),
        ..Default::default()
    };
    store
        .save_sync_snapshot_scoped(&scope_a, 5, &[thread_a.clone()])
        .expect("seed A");
    store
        .save_sync_snapshot_scoped(&scope_b, 8, &[thread_b.clone()])
        .expect("seed B");

    let mut harness = DeskNativeZaloTestHarness::with_settings_for_test(LoadedDeskSettings {
        cfg: BridgeConfig {
            base_url: origin.to_string(),
            api_token: "ctk_sale_a".to_string(),
        },
        sender_name: "Sale A".to_string(),
        ..Default::default()
    });
    harness.set_local_cache_for_test(store.clone());

    // 1. Before authentication (BootstrapLoaded), NO preauth threads are loaded!
    assert_eq!(harness.bridge_threads_len_for_test(), 0);
    assert!(harness.active_cache_scope_for_test().is_none());

    let ctx = eframe::egui::Context::default();
    let gen_a = harness.config_gen_for_test();

    // 2. Authenticate User A -> scope A validated, threads hydrated from scope A
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_a,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            current_user: Some(user_a.clone()),
            ..Default::default()
        }),
    );
    assert_eq!(harness.current_user_id_for_test(), Some("usr_a"));
    assert_eq!(harness.active_cache_scope_for_test(), Some(&scope_a));
    assert_eq!(harness.bridge_threads_len_for_test(), 1);
    harness.set_draft_text("conv_a", "Nháp riêng của Sale A");
    assert_eq!(harness.draft_text("conv_a"), "Nháp riêng của Sale A");

    // 3. Switch token on the SAME origin to User B -> clears User A drafts & memory caches, preserves User B disk cache
    harness
        .reconfigure_for_test(origin, "ctk_sale_b", "Sale B", false)
        .expect("reconfigure same origin new token");
    assert!(harness.current_user_id_for_test().is_none());
    assert!(harness.active_cache_scope_for_test().is_none());
    assert_eq!(harness.bridge_threads_len_for_test(), 0);
    assert_eq!(harness.draft_text("conv_a"), "");
    // User A disk scope cleared; User B disk scope untouched!
    assert!(store.load_sync_snapshot_scoped(&scope_a).is_none());
    assert!(store.load_sync_snapshot_scoped(&scope_b).is_some());

    // 4. Delayed response from prior session (old config_gen) MUST be ignored!
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_a,
        DeskEvent::ThreadsLoaded {
            request_seq: 1,
            append: false,
            response: DeskThreadsResponse {
                ok: true,
                total: 1,
                has_more: false,
                next_cursor: None,
                sync_cursor: Some(99),
                stop_all: Some(false),
                who_counts: DeskWhoCounts::default(),
                threads: vec![thread_a],
                ..DeskThreadsResponse::default()
            },
        },
    );
    assert_eq!(harness.bridge_threads_len_for_test(), 0);

    // 5. Authenticate User B -> loads scope B; then 401 AuthDenied revokes & clears scope B and renders Vietnamese denial
    let gen_b = harness.config_gen_for_test();
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_b,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            current_user: Some(user_b),
            ..Default::default()
        }),
    );
    assert_eq!(harness.current_user_id_for_test(), Some("usr_b"));
    assert_eq!(harness.bridge_threads_len_for_test(), 1);

    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_b,
        DeskEvent::AuthDenied {
            status: 403,
            detail: "Tài khoản không có quyền truy cập nội dung này (HTTP 403).".to_string(),
            revoked: false,
        },
    );
    let (banner_403, is_err_403) = harness.status_banner_for_test();
    assert!(is_err_403);
    assert!(banner_403.contains("không có quyền"));

    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_b,
        DeskEvent::AuthDenied {
            status: 401,
            detail: "Phiên đăng nhập đã bị thu hồi từ máy chủ. Đã xóa bộ nhớ đệm cục bộ.".to_string(),
            revoked: true,
        },
    );
    assert!(harness.current_user_id_for_test().is_none());
    assert!(harness.active_cache_scope_for_test().is_none());
    assert_eq!(harness.bridge_threads_len_for_test(), 0);
    assert!(store.load_sync_snapshot_scoped(&scope_b).is_none());
    let (banner_401, is_err_401) = harness.status_banner_for_test();
    assert!(is_err_401);
    assert!(banner_401.contains("thu hồi"));
    // Operator settings preserved!
    let (cfg_after, sender_after) = harness.active_settings_for_test();
    assert_eq!(cfg_after.base_url, origin);
    assert_eq!(sender_after, "Sale B");

    // 6. Takeover conflict renders Vietnamese error
    let gen_c = harness.config_gen_for_test();
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_c,
        DeskEvent::ThreadClaimed {
            conv_id: "conv_b".to_string(),
            ok: false,
            conflict: true,
            handoff_state: String::new(),
            handoff_version: None,
            assignment: None,
            detail: "Hội thoại vừa được người khác tiếp quản hoặc thay đổi trạng thái. Đang tải lại...".to_string(),
        },
    );
    let (banner_409, is_err_409) = harness.status_banner_for_test();
    assert!(is_err_409);
    assert!(banner_409.contains("tiếp quản"));

    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn b6_manual_send_carries_expected_handoff_version_and_b7_policy_change_cancels_in_flight_config_gen() {
    use zalo_rust::citilap_bridge::{DeskCapabilities, DeskSafetyState};

    // B6: DeskSafetyState::prepare_send_message wires active_conv.handoff_version
    let mut safety = DeskSafetyState::default();
    safety.connected = true;
    safety.bootstrap_loaded = true;
    safety.selected_conv_id = Some("conv_a".to_string());
    safety.active_conv = Some(DeskThread {
        id: "conv_a".to_string(),
        account_id: "acc_a".to_string(),
        handoff_state: "HUMAN_ACTIVE".to_string(),
        handoff_version: Some(7),
        capabilities: DeskCapabilities {
            send_text: true,
            ..Default::default()
        },
        ..Default::default()
    });
    safety.draft_mut("conv_a").text = "Chào anh ạ".to_string();
    let req = safety
        .prepare_send_message("conv_a", "Sale A")
        .expect("manual send prepared");
    assert_eq!(req.expected_handoff_version, Some(7));

    // B7: Repeated BootstrapLoaded with changed grants cancels config_gen and drops stale in-flight responses
    let dir = unique_temp_dir("citilap_p11_b7_policy_epoch");
    let store = DeskLocalCacheStore::new(dir.clone());
    let origin = "http://127.0.0.1:8080";
    let user_v1 = make_user("usr_a", "SALE", &["acc_a", "acc_b"], "fp_v1");
    let user_v2 = make_user("usr_a", "SALE", &["acc_a"], "fp_v2");
    let scope_v1 = DeskCacheScope::from_validated(origin, &user_v1).expect("scope v1");
    let scope_v2 = DeskCacheScope::from_validated(origin, &user_v2).expect("scope v2");

    let mut harness = DeskNativeZaloTestHarness::with_settings_for_test(LoadedDeskSettings {
        cfg: BridgeConfig {
            base_url: origin.to_string(),
            api_token: "ctk_sale_a".to_string(),
        },
        sender_name: "Sale A".to_string(),
        ..Default::default()
    });
    harness.set_local_cache_for_test(store.clone());
    let ctx = eframe::egui::Context::default();
    let gen_v1 = harness.config_gen_for_test();

    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_v1,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            current_user: Some(user_v1),
            ..Default::default()
        }),
    );
    assert_eq!(harness.active_cache_scope_for_test(), Some(&scope_v1));

    // Grants shrink -> BootstrapLoaded delivers user_v2 -> config_gen MUST advance!
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_v1,
        DeskEvent::BootstrapLoaded(DeskBootstrap {
            ok: true,
            current_user: Some(user_v2),
            ..Default::default()
        }),
    );
    assert_eq!(harness.active_cache_scope_for_test(), Some(&scope_v2));
    let gen_v2 = harness.config_gen_for_test();
    assert_ne!(gen_v2, gen_v1, "policy change must cancel prior config_gen");

    // In-flight ThreadsLoaded from gen_v1 carrying disallowed acc_b MUST be dropped
    harness.apply_event_with_config_gen_for_test(
        &ctx,
        gen_v1,
        DeskEvent::ThreadsLoaded {
            request_seq: 1,
            append: false,
            response: DeskThreadsResponse {
                ok: true,
                total: 1,
                has_more: false,
                next_cursor: None,
                sync_cursor: Some(12),
                stop_all: Some(false),
                who_counts: DeskWhoCounts::default(),
                threads: vec![DeskThread {
                    id: "conv_b_stale".to_string(),
                    account_id: "acc_b".to_string(),
                    ..Default::default()
                }],
                ..DeskThreadsResponse::default()
            },
        },
    );
    assert_eq!(harness.bridge_threads_len_for_test(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn p33_bootstrap_replays_from_scoped_checkpoint_before_accepting_live_events() {
    let ctx = eframe::egui::Context::default();
    let origin = "http://127.0.0.1:8080";
    let dir = unique_temp_dir("p33_checkpoint");
    let store = DeskLocalCacheStore::new(dir.clone());
    let user = make_user("sale", "SALE", &["long"], "v1");
    let scope = DeskCacheScope::from_validated(origin, &user).expect("scope");
    store.save_sync_snapshot_scoped(&scope, 7, &[]).expect("seed");
    let mut h = DeskNativeZaloTestHarness::with_settings_for_test(LoadedDeskSettings {
        cfg: BridgeConfig { base_url: origin.into(), api_token: "offline_sale".into() },
        ..Default::default()
    });
    h.set_local_cache_for_test(store);
    let rx = h.attach_mock_cmd_channel();
    h.apply_event_for_test(&ctx, DeskEvent::BootstrapLoaded(DeskBootstrap {
        ok: true, current_user: Some(user), latest_cursor: 21, ..Default::default()
    }));
    assert_eq!(h.sync_cursor_for_test(), Some(7));
    assert!(rx.try_iter().any(|c| matches!(c, DeskCmd::FetchSync { query } if query.after_cursor == 7)));
    h.apply_event_for_test(&ctx, DeskEvent::SseSyncConnected {
        latest_cursor: 22, next_cursor: Some(22), replay_count: 0,
        has_more: false, resync_required: false, resync_reason: None,
    });
    assert!(h.sync_catchup_pending_for_test());
    assert_eq!(h.sync_cursor_for_test(), Some(7));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn p07_open_viewer_refreshes_grants_and_revocation_cancels_media() {
    let ctx = eframe::egui::Context::default();
    let mut h = DeskNativeZaloTestHarness::with_settings_for_test(LoadedDeskSettings {
        cfg: BridgeConfig { base_url: "http://127.0.0.1:8080".into(), api_token: "fixture".into() },
        ..Default::default()
    });
    let rx = h.attach_mock_cmd_channel();
    let mut user = make_user("sale", "SALE", &["acc"], "same");
    user.permissions.insert("read_attachments".into(), true);
    let boot = |user| DeskEvent::BootstrapLoaded(DeskBootstrap {
        ok: true, current_user: Some(user), ..Default::default()
    });
    h.apply_event_for_test(&ctx, boot(user.clone()));
    let url = "/api/desk/v1/media/test/bytes";
    h.seed_ready_image(&ctx, url, eframe::egui::ColorImage::filled([1,1], eframe::egui::Color32::WHITE), vec![1]);
    h.open_image_viewer(vec![url.into()], 0, "Test", "");
    h.open_doc_viewer_loading(url, "test.csv");
    assert!(h.doc_viewer_loading_and_error().is_some());
    let generation = h.current_media_generation();
    assert!(h.image_viewer_state().is_some());
    assert_eq!(h.image_cache_len(), 1);
    rx.try_iter().for_each(drop);
    h.check_cache_age_for_test(&ctx, 10);
    assert!(rx.try_iter().any(|cmd| matches!(cmd, DeskCmd::Bootstrap)));
    user.permissions.insert("read_attachments".into(), false);
    h.apply_event_for_test(&ctx, boot(user));
    assert!(h.image_viewer_state().is_none());
    assert_eq!(h.image_cache_len(), 0);
    assert_ne!(h.current_media_generation(), generation);
    assert!(h.doc_viewer_loading_and_error().is_none());
    rx.try_iter().for_each(drop);
    h.request_previews_for_test("https://content.pancake.vn/test.png");
    assert!(h.doc_viewer_loading_and_error().is_none());
    assert!(h.image_viewer_state().is_none());
    assert!(!rx.try_iter().any(|cmd| matches!(cmd, DeskCmd::FetchDocument { .. } | DeskCmd::FetchImage { .. })));
}

#[test]
fn p32_cache_refresh_retries_until_verified_and_stops_after_revocation() {
    let ctx = eframe::egui::Context::default();
    let mut h = DeskNativeZaloTestHarness::with_settings_for_test(LoadedDeskSettings {
        cfg: BridgeConfig {
            base_url: "http://127.0.0.1:8080".into(),
            api_token: "offline_sale".into(),
        },
        ..Default::default()
    });
    let rx = h.attach_mock_cmd_channel();
    let count = || rx.try_iter().filter(|c| matches!(c, DeskCmd::Bootstrap)).count();
    let boot = DeskBootstrap {
        ok: true,
        current_user: Some(make_user("sale", "SALE", &["long"], "v1")),
        ..Default::default()
    };
    h.apply_event_for_test(&ctx, DeskEvent::BootstrapLoaded(boot.clone()));
    h.set_draft_text("conv", "draft");
    count();
    h.check_cache_age_for_test(&ctx, 599);
    assert_eq!(count(), 0);
    h.check_cache_age_for_test(&ctx, 600);
    assert_eq!(count(), 1);
    h.apply_event_for_test(&ctx, DeskEvent::BootstrapLoaded(DeskBootstrap {
        ok: false,
        ..Default::default()
    }));
    h.check_cache_age_for_test(&ctx, 629);
    assert_eq!(count(), 0);
    h.check_cache_age_for_test(&ctx, 630);
    assert_eq!(count(), 1);
    h.check_cache_age_for_test(&ctx, 660);
    assert_eq!(count(), 1);
    h.apply_event_for_test(&ctx, DeskEvent::BootstrapLoaded(boot.clone()));
    h.check_cache_age_for_test(&ctx, 599);
    assert_eq!(count(), 0);
    assert_eq!(h.draft_text("conv"), "draft");
    h.check_cache_age_for_test(&ctx, 600);
    assert_eq!(count(), 1);
    h.apply_event_for_test(&ctx, DeskEvent::AuthDenied {
        status: 401,
        detail: String::new(),
        revoked: true,
    });
    h.check_cache_age_for_test(&ctx, 900);
    h.poll_events_at_for_test(&ctx, 901.0);
    h.poll_events_at_for_test(&ctx, 1000.0);
    assert_eq!(count(), 0);
    assert!(h.current_user_id_for_test().is_none());
    assert_eq!(h.draft_text("conv"), "");
    h.apply_event_for_test(&ctx, DeskEvent::BootstrapLoaded(boot));
    assert!(h.current_user_id_for_test().is_some());
    h.check_cache_age_for_test(&ctx, -1);
    assert!(h.current_user_id_for_test().is_none());
}

#[test]
fn p32_sale_cache_expires_offline_or_immediately_on_grant_change() {
    for offline in [true, false] {
        let ctx = eframe::egui::Context::default();
        let origin = "http://127.0.0.1:8080";
        let dir = unique_temp_dir("p32_cache");
        let store = DeskLocalCacheStore::new(dir.clone());
        let user = make_user("sale_a", "SALE", &["long"], "long_v1");
        let scope = DeskCacheScope::from_validated(origin, &user).expect("scope");
        let mut h = DeskNativeZaloTestHarness::with_settings_for_test(LoadedDeskSettings {
            cfg: BridgeConfig { base_url: origin.into(), api_token: "test_sale".into() },
            ..Default::default()
        });
        h.set_local_cache_for_test(store.clone());
        let generation = h.config_gen_for_test();
        let boot = DeskBootstrap { ok: true, current_user: Some(user), ..Default::default() };
        h.apply_event_with_config_gen_for_test(&ctx, generation, DeskEvent::BootstrapLoaded(boot.clone()));
        store.save_sync_snapshot_scoped(&scope, 5, &[]).expect("snapshot");
        h.set_draft_text("conv", "private");
        h.check_cache_age_for_test(&ctx, 899);
        assert_eq!(h.draft_text("conv"), "private");
        assert!(store.load_sync_snapshot_scoped(&scope).is_some());
        if offline {
            h.check_cache_age_for_test(&ctx, 900);
        } else {
            h.apply_event_with_config_gen_for_test(&ctx, generation, DeskEvent::SseSyncConnected {
                latest_cursor: 6, next_cursor: None, replay_count: 0, has_more: false,
                resync_required: true, resync_reason: Some("PERMISSIONS_CHANGED".into()),
            });
        }
        h.apply_event_with_config_gen_for_test(&ctx, generation, DeskEvent::BootstrapLoaded(boot));
        assert!(h.active_cache_scope_for_test().is_none());
        assert!(h.current_user_id_for_test().is_none());
        assert_eq!(h.draft_text("conv"), "");
        assert!(store.load_sync_snapshot_scoped(&scope).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
