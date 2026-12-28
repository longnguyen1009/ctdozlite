use eframe::egui;
use serde_json::json;
use zalo_rust::citilap_bridge::{
    format_verified_source_badge, resolve_desk_quote_preview, DeskCmd, DeskEvent, DeskRuntimeMode, DeskSyncEvent,
    DeskSyncResponse, DeskThreadsResponse, LoadedDeskSettings,
};
use zalo_rust::gui::DeskRuntimeModeTestHarness;

const BADGE: &str = "Zalo · Demo P1 · UIN 9010019";

fn page(index: usize) -> DeskThreadsResponse {
    let threads: Vec<_> = (0..135)
        .rev()
        .skip(index * 60)
        .take(60)
        .map(|i| {
            json!({
                "id": format!("p1_{i:03}"), "peer_kind":"GROUP", "channel_type":"ZALO",
                "account_id":"acc_zalo_9010019", "last_sender_origin":"CUSTOMER",
                "last_sender_name":format!("Member {i}"), "last_message_ts_ms":1000 * (i/2),
                "avatar_url":format!("https://s120-ava-talk.zadn.vn/group/{i}.jpg"),
                "source_refs":{"verified":true, "badge_text":BADGE},
                "is_unread":i%3==0, "unread_count":if i%3==0 {2} else {0},
                "who":if i%3==0 {"you"} else {"owner"}
            })
        })
        .collect();
    serde_json::from_value(json!({
        "ok":true, "threads":threads, "total":135, "has_more":index<2,
        "next_cursor":(index<2).then(||format!("page{}",index+1)),
        "who_counts":{"all":135,"you":45,"owner":90,"unread":90},
        "filter_counts":{"all":135,"unread":45}
    }))
    .unwrap()
}

fn incoming(cursor: i64) -> DeskSyncEvent {
    DeskSyncEvent {
        cursor,
        event_type: "message.created".into(),
        account_id: "acc_zalo_9010019".into(),
        conversation_id: "p1_134".into(),
        entity_id: format!("msg{cursor}"),
        created_at_ms: cursor * 10000,
        data: json!({"message_id":format!("msg{cursor}"),"content_text":format!("Body {cursor}"),
            "sender_name":format!("Member {cursor}"),"sender_origin":"CUSTOMER",
            "sender_id":cursor.to_string(), "content_kind":"TEXT",
            "sender_avatar_url":format!("https://s120-ava-talk.zadn.vn/member/{cursor}.jpg"),
            "reply_to":(cursor == 14).then(|| json!({"id":"msg11","sender_name":"Stale member"})),
            "created_at_ms":cursor*10000}),
        ..Default::default()
    }
}

#[test]
fn same_sale_scope_three_pages_and_interrupted_replay() {
    let ctx = egui::Context::default();
    for mode in [DeskRuntimeMode::Host, DeskRuntimeMode::Client] {
        let (mut runtime, _) = DeskRuntimeModeTestHarness::new(LoadedDeskSettings::default(), mode);
        runtime.apply_bootstrap(
            serde_json::from_value(json!({
                "ok":true,"accounts":[{"id":"acc_zalo_9010019","name":"Demo P1"}],
                "current_user":{"user_id":"usr_p1_list","role":"SALE","permissions":{"view":true,"read_attachments":true},
                    "account_scope_mode":"EXPLICIT","allowed_account_ids":["acc_zalo_9010019"]}
            }))
            .unwrap(),
        );
        let mut desk = runtime.into_sync_harness();
        let rx = desk.attach_mock_cmd_channel();
        for (index, loaded) in [60, 120, 135].into_iter().enumerate() {
            desk.request_page_for_test(index > 0);
            let DeskCmd::FetchThreads {
                request_seq,
                append,
                query,
            } = rx.try_recv().unwrap()
            else {
                panic!("page request")
            };
            assert_eq!(append, index > 0);
            assert_eq!(query.cursor, (index > 0).then(|| format!("page{index}")));
            desk.apply_event_for_test(
                &ctx,
                DeskEvent::ThreadsLoaded {
                    request_seq,
                    append,
                    response: page(index),
                },
            );
            assert_eq!(desk.threads().len(), loaded);
            let (total, who, filters) = desk.list_counts_for_test();
            assert_eq!(
                (
                    total,
                    who.all,
                    who.you,
                    who.owner,
                    who.unread,
                    filters.unread
                ),
                (Some(135), 135, 45, 90, 90, 45)
            );
        }
        desk.request_page_for_test(true);
        assert!(rx.try_recv().is_err());
        for (i, row) in desk.threads().iter().rev().enumerate() {
            assert_eq!(row.id, format!("p1_{i:03}"));
            assert_eq!(row.last_sender_name, format!("Member {i}"));
            assert_eq!(row.last_sender_origin, "CUSTOMER");
            assert_eq!(row.peer_kind, "GROUP");
            assert_eq!(row.who, if i % 3 == 0 { "you" } else { "owner" });
            assert_eq!(
                format_verified_source_badge(row),
                (format!("Gửi bằng: {BADGE}"), true)
            );
            assert_eq!(
                row.avatar_url,
                format!("https://s120-ava-talk.zadn.vn/group/{i}.jpg")
            );
        }
        desk.set_active_conv_and_messages(desk.threads()[0].clone(), vec![]);
        desk.set_draft_text("p1_134", "Nháp chưa gửi");
        desk.set_sync_cursor_for_test(10);
        let init = |n| DeskEvent::SseSyncConnected {
            latest_cursor: 14,
            next_cursor: Some(12),
            replay_count: n,
            has_more: true,
            resync_required: false,
            resync_reason: None,
        };
        desk.apply_event_for_test(&ctx, init(2));
        desk.apply_event_for_test(&ctx, DeskEvent::SseSyncEvent(incoming(11)));
        desk.apply_event_for_test(&ctx, DeskEvent::SseDisconnected);
        assert!(!desk.sse_connected());
        assert_eq!(desk.sync_cursor_for_test(), Some(11));
        desk.apply_event_for_test(&ctx, init(1));
        assert!(desk.sse_connected());
        desk.apply_event_for_test(&ctx, DeskEvent::SseSyncEvent(incoming(12)));
        assert!(desk.sync_catchup_pending_for_test());
        desk.apply_event_for_test(
            &ctx,
            DeskEvent::SyncDeltaLoaded(DeskSyncResponse {
                ok: true,
                after_cursor: 12,
                next_cursor: 14,
                latest_cursor: 14,
                events: vec![incoming(12), incoming(13), incoming(14)],
                ..Default::default()
            }),
        );
        assert_eq!(desk.sync_cursor_for_test(), Some(14));
        assert!(!desk.sync_catchup_pending_for_test());
        assert_eq!(desk.selected_conv_id(), Some("p1_134"));
        assert_eq!(desk.draft_text_for_test("p1_134"), "Nháp chưa gửi");
        assert_eq!(
            desk.active_messages()
                .iter()
                .map(|m| m.id.as_str())
                .collect::<Vec<_>>(),
            ["msg11", "msg12", "msg13", "msg14"]
        );
        assert_eq!(desk.threads().len(), 135);
        assert_eq!(desk.threads()[0].last_sender_name, "Member 14");
        let messages = desk.active_messages();
        for (i, msg) in messages.iter().enumerate() {
            let member = i + 11;
            assert_eq!(msg.sender_id, member.to_string());
            assert_eq!(msg.sender_name, format!("Member {member}"));
            assert_eq!(msg.sender_avatar_url, format!("https://s120-ava-talk.zadn.vn/member/{member}.jpg"));
        }
        let quote = resolve_desk_quote_preview(messages, messages[3].reply_to.as_ref().unwrap());
        assert_eq!(quote.target_idx, Some(0));
        assert_eq!(quote.sender_name, "Member 11");
        assert_eq!(quote.snippet, "Body 11");
        for (i, row) in desk.threads().iter().rev().enumerate() {
            assert_eq!(row.id, format!("p1_{i:03}"));
            assert_eq!(row.is_unread, i % 3 == 0);
            assert_eq!(row.unread_count, if i % 3 == 0 { 2 } else { 0 });
        }
        let mut fetches = vec![];
        let mut seeded = vec![];
        let mut refreshed = 0;
        for cmd in rx.try_iter() {
            match cmd {
                DeskCmd::FetchThreads {
                    request_seq,
                    append,
                    query,
                } => {
                    use zalo_rust::citilap_bridge::build_threads_query_params;
                    assert!(!append && query.cursor.is_none());
                    let params = build_threads_query_params(&query, 60);
                    let limit: usize = params
                        .iter()
                        .find(|p| p.0 == "limit")
                        .unwrap()
                        .1
                        .parse()
                        .unwrap();
                    let mut response = page(0);
                    response.threads = (0..3).flat_map(|n| page(n).threads).take(limit).collect();
                    response.threads[0].last_sender_name = "Member 14".into();
                    response.has_more = limit < 135;
                    response.next_cursor = response.has_more.then(|| "page1".into());
                    desk.apply_event_for_test(
                        &ctx,
                        DeskEvent::ThreadsLoaded {
                            request_seq,
                            append,
                            response,
                        },
                    );
                    assert_eq!(desk.threads().len(), 135, "refresh truncated loaded pages");
                    assert_eq!(desk.selected_conv_id(), Some("p1_134"));
                    assert_eq!(desk.draft_text_for_test("p1_134"), "Nháp chưa gửi");
                    for (i, row) in desk.threads().iter().rev().enumerate() {
                        assert_eq!(row.id, format!("p1_{i:03}"));
                        assert_eq!(row.is_unread, i % 3 == 0);
                    }
                    refreshed += 1;
                }
                DeskCmd::FetchSync { query } => fetches.push(query.after_cursor),
                DeskCmd::SeedSyncCursor { cursor } => seeded.push(cursor),
                DeskCmd::MarkRead(_) | DeskCmd::SendMessage { .. } => panic!("unexpected mutation"),
                _ => {}
            }
        }
        assert_eq!(fetches, [12]);
        assert!(refreshed >= 2);
        assert!(seeded.contains(&11) && seeded.contains(&14));
    }
}

#[test]
fn group_avatar_push_rejects_personal_or_untrusted_urls_and_reads_legacy_queue() {
    use zalo_rust::chat::{ChatMessage, Thread};
    use zalo_rust::citilap_bridge::{
        build_zalo_push_message, clamp_zalo_push_message, DeskZaloPushMessage,
    };
    let url = "https://s120-ava-talk.zadn.vn/group/1.jpg";
    let msg = ChatMessage {
        id: "90101".into(),
        text: "Test".into(),
        ..Default::default()
    };
    for (group, src, expected) in [
        (true, url, Some(url)),
        (
            true,
            "https://s120-ava-talk.zadn.vn/default",
            Some("https://s120-ava-talk.zadn.vn/default"),
        ),
        (true, "https://-ava-talk.zadn.vn/group.jpg", None),
        (true, "https://a..b-ava-talk.zadn.vn/group.jpg", None),
        (false, url, None),
        (
            true,
            "https://s120-ava-talk.zadn.vn.evil.invalid/avatar.jpg",
            None,
        ),
        (
            true,
            "https://s120-ava-talk.zadn.vn/avatar.jpg?token=ignored",
            None,
        ),
        (true, "multi:example", None),
    ] {
        let thread = Thread {
            id: "50001".into(),
            is_group: group,
            avatar: Some(src.into()),
            ..Default::default()
        };
        let push = build_zalo_push_message("9010021", &thread, &msg).unwrap();
        let mut wire = serde_json::to_value(clamp_zalo_push_message(&push)).unwrap();
        assert_eq!(wire.get("groupAvatar").and_then(|v| v.as_str()), expected);
        wire.as_object_mut().unwrap().remove("groupAvatar");
        let legacy: DeskZaloPushMessage = serde_json::from_value(wire).unwrap();
        assert_eq!(legacy.group_avatar, None);
    }
}

#[test]
fn refresh_above_api_limit_follows_cursor_and_removes_revoked_rows() {
    use zalo_rust::citilap_bridge::{build_threads_query_params, DeskThread};
    use zalo_rust::gui::DeskNativeZaloTestHarness;
    let ctx = egui::Context::default();
    let mut desk = DeskNativeZaloTestHarness::new(vec![], vec![]);
    let rx = desk.attach_mock_cmd_channel();
    let response = |start: usize, end: usize, total: usize| DeskThreadsResponse {
        ok: true,
        total,
        has_more: end < total,
        next_cursor: (end < total).then(|| format!("at{end}")),
        threads: (start..end)
            .map(|i| DeskThread {
                id: format!("row{i}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    for start in [0, 60, 120, 180] {
        desk.request_page_for_test(start > 0);
        let DeskCmd::FetchThreads {
            request_seq,
            append,
            ..
        } = rx.try_recv().unwrap()
        else {
            panic!("page")
        };
        desk.apply_event_for_test(
            &ctx,
            DeskEvent::ThreadsLoaded {
                request_seq,
                append,
                response: response(start, (start + 60).min(235), 235),
            },
        );
    }
    assert_eq!(desk.threads().len(), 235);
    desk.apply_event_for_test(&ctx, DeskEvent::SseSyncEvent(incoming(11)));
    for (start, end) in [(0, 200), (200, 221)] {
        let DeskCmd::FetchThreads {
            request_seq,
            append,
            query,
        } = rx.try_recv().unwrap()
        else {
            panic!("refresh")
        };
        assert_eq!(append, start > 0);
        assert_eq!(query.cursor, (start > 0).then(|| "at200".into()));
        assert!(build_threads_query_params(&query, 60)
            .contains(&("limit", if append { "60" } else { "200" }.to_owned())));
        desk.apply_event_for_test(
            &ctx,
            DeskEvent::ThreadsLoaded {
                request_seq,
                append,
                response: response(start, end, 221),
            },
        );
    }
    assert_eq!(
        desk.bridge_thread_ids(),
        (0..221).map(|i| format!("row{i}")).collect::<Vec<_>>()
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn host_native_avatar_respects_sale_attachment_permission() {
    use zalo_rust::chat::Thread;
    use zalo_rust::citilap_bridge::{DeskThread, NativeZaloSnapshot};
    let url = "https://s120-ava-talk.zadn.vn/group/1.jpg";
    for allowed in [false, true] {
        let (mut runtime, _) =
            DeskRuntimeModeTestHarness::new(Default::default(), DeskRuntimeMode::Host);
        runtime.apply_bootstrap(serde_json::from_value(json!({
            "ok":true, "current_user":{"role":"SALE","permissions":{"view":true,"read_attachments":allowed}},
            "connections":[{"id":"conn","external_id":"9010021","connector_type":"zalo_ctdozlite","account_id":"demo","enabled":true}]
        })).unwrap());
        let mut desk = runtime.into_sync_harness();
        let tmp = tempfile::tempdir().unwrap();
        desk.set_zalo_push_queue_root_for_test(tmp.path().to_path_buf());
        desk.sync_native(NativeZaloSnapshot {
            logged_in: true,
            user_uin: "9010021".into(),
            threads: vec![Thread {
                id: "50001".into(),
                is_group: true,
                avatar: Some(url.into()),
                ..Default::default()
            }],
            ..Default::default()
        });
        let rx = desk.attach_mock_cmd_channel();
        desk.request_page_for_test(false);
        let DeskCmd::FetchThreads {
            request_seq,
            append,
            ..
        } = rx.try_recv().unwrap()
        else {
            panic!("page")
        };
        let row = DeskThread {
            id: "demo1".into(),
            channel_type: "ZALO".into(),
            account_id: "demo".into(),
            peer_kind: "GROUP".into(),
            external_thread_id: "zalo:conn:50001".into(),
            ..Default::default()
        };
        desk.apply_event_for_test(
            &egui::Context::default(),
            DeskEvent::ThreadsLoaded {
                request_seq,
                append,
                response: DeskThreadsResponse {
                    ok: true,
                    total: 1,
                    threads: vec![row],
                    ..Default::default()
                },
            },
        );
        assert_eq!(desk.threads()[0].avatar_url, if allowed { url } else { "" });
    }
}
