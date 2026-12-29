use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;
use tokio::sync::Mutex;
use zalo_rust::call::{
    extract_self_uid32, is_self_originated_call_event, should_ignore_incoming_voip_control,
    CallBridge,
};
use zalo_rust::gui::{GuiEvent, GuiTx};
use zalo_rust::session::{LoginInfo, Session};

const SELF_UIN: &str = "1000010000000000001";
const SELF_UID32: &str = "200002";
const SELF_ZPW_SEK: &str = "fake.200002.1";
const PEER_UIN: &str = "9999999900000000001";
const PEER_UID32: &str = "300003";
const PEER2_UID32: &str = "300004";
const GROUP_ID: &str = "800008";

fn fresh_ts_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(1_700_000_000_000)
}

fn make_test_bridge(use_login_sek_fallback: bool) -> (CallBridge, mpsc::Receiver<GuiEvent>) {
    let mut sess = Session::new(false, false, false).expect("offline session");
    sess.login = Some(LoginInfo {
        uin: SELF_UIN.to_string(),
        zpw_sek: SELF_ZPW_SEK.to_string(),
        display_name: "Test Self".to_string(),
        ..Default::default()
    });
    if !use_login_sek_fallback {
        sess.zpw_sek = Some(SELF_ZPW_SEK.to_string());
    }
    let session = Arc::new(Mutex::new(sess));
    let (tx, rx) = mpsc::channel();
    let gui_tx = GuiTx::new(tx, eframe::egui::Context::default());
    let bridge = CallBridge::spawn(session, gui_tx, eframe::egui::Context::default());
    (bridge, rx)
}

async fn drain_events_for(
    rx: &mpsc::Receiver<GuiEvent>,
    window: Duration,
) -> Vec<GuiEvent> {
    let deadline = Instant::now() + window;
    let mut out = Vec::new();
    while Instant::now() < deadline {
        while let Ok(ev) = rx.try_recv() {
            out.push(ev);
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    while let Ok(ev) = rx.try_recv() {
        out.push(ev);
    }
    out
}

async fn wait_for_event<F>(
    rx: &mpsc::Receiver<GuiEvent>,
    timeout: Duration,
    mut pred: F,
) -> Option<GuiEvent>
where
    F: FnMut(&GuiEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        while let Ok(ev) = rx.try_recv() {
            if pred(&ev) {
                return Some(ev);
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    None
}

fn count_incoming_calls(events: &[GuiEvent]) -> usize {
    events
        .iter()
        .filter(|ev| matches!(ev, GuiEvent::IncomingCall { .. }))
        .count()
}

#[test]
fn answer_and_group_answer_when_idle_never_synthesize_incoming_call() {
    let media_params = serde_json::to_string(&json!({
        "sessId": "fake-sess-123",
        "extendData": "{\"callType\":0}",
        "rtpIP": "127.0.0.1:4200"
    }))
    .expect("serialize params");

    let cases = [
        (
            "answer",
            json!({
                "callId": 4101,
                "status": 5,
                "uidN": PEER_UIN,
                "uidFrom": PEER_UID32
            }),
        ),
        (
            "group_answer",
            json!({
                "callId": 4102,
                "status": 5,
                "uidN": PEER_UIN,
                "fromId": PEER_UID32
            }),
        ),
        (
            "answer",
            json!({
                "callId": 4103,
                "status": 0,
                "uidN": PEER_UIN,
                "uidFrom": PEER_UID32,
                "params": media_params
            }),
        ),
        (
            "group_answer",
            json!({
                "callId": 4104,
                "status": 0,
                "uidN": PEER_UIN,
                "fromId": PEER_UID32,
                "extraData": "{\"status\":0}",
                "params": media_params
            }),
        ),
        (
            "answer",
            json!({
                "callId": 4105,
                "status": 3,
                "uidN": PEER_UIN,
                "uidFrom": PEER_UID32,
                "params": media_params
            }),
        ),
        (
            "group_answer",
            json!({
                "callId": 4106,
                "status": 3,
                "uidN": PEER_UIN,
                "fromId": PEER_UID32,
                "extraData": "{\"status\":3}"
            }),
        ),
    ];

    for (act, payload) in &cases {
        assert!(
            should_ignore_incoming_voip_control(
                act,
                payload,
                false,
                false,
                SELF_UIN,
                SELF_UID32,
            ),
            "{act} with idle state must be ignored: {payload}"
        );
        assert!(
            !should_ignore_incoming_voip_control(
                act,
                payload,
                true,
                false,
                SELF_UIN,
                SELF_UID32,
            ),
            "{act} with active call must pass to active handler: {payload}"
        );
    }
}

#[test]
fn self_originated_request_and_group_request_are_rejected() {
    assert_eq!(extract_self_uid32(None), "");
    assert_eq!(extract_self_uid32(Some("")), "");
    assert_eq!(extract_self_uid32(Some("no_dots")), "");
    assert_eq!(extract_self_uid32(Some("fake.")), "");
    assert_eq!(extract_self_uid32(Some(SELF_ZPW_SEK)), SELF_UID32);
    assert_eq!(extract_self_uid32(Some("fake. 200002 .1")), SELF_UID32);

    let params_from_id = serde_json::to_string(&json!({ "fromId": 200002 })).expect("json");
    let params_caller_id =
        serde_json::to_string(&json!({ "callerId": SELF_UIN })).expect("json");
    let params_uid_from =
        serde_json::to_string(&json!({ "uidFrom": SELF_UID32 })).expect("json");
    let params_uid_n = serde_json::to_string(&json!({ "uidN": SELF_UIN })).expect("json");
    let params_host_call =
        serde_json::to_string(&json!({ "hostCall": 200002 })).expect("json");

    let self_cases = [
        ("request", false, json!({ "uidN": SELF_UIN, "uidFrom": PEER_UID32 })),
        ("group_request", true, json!({ "uidN": SELF_UIN, "fromId": PEER_UID32 })),
        ("request", false, json!({ "uidFrom": SELF_UID32 })),
        ("request", false, json!({ "uidFrom": 200002 })),
        ("group_request", true, json!({ "fromId": SELF_UID32 })),
        ("group_request", true, json!({ "fromId": 200002 })),
        ("request", false, json!({ "callerId": SELF_UIN })),
        ("request", false, json!({ "params": params_from_id })),
        ("request", false, json!({ "params": params_caller_id })),
        ("request", false, json!({ "params": params_uid_from })),
        ("group_request", true, json!({ "params": params_uid_n })),
        ("group_request", true, json!({ "hostCall": SELF_UID32 })),
        ("group_request", true, json!({ "hostCall": 200002 })),
        ("group_request", true, json!({ "params": params_host_call })),
    ];

    for (act, is_group, data) in &self_cases {
        assert!(
            is_self_originated_call_event(data, SELF_UIN, SELF_UID32, *is_group),
            "expected self-originated=true for {act} {data}"
        );
        assert!(
            should_ignore_incoming_voip_control(
                act,
                data,
                false,
                false,
                SELF_UIN,
                SELF_UID32,
            ),
            "expected ignore=true for {act} {data}"
        );
    }

    let peer_group_invite_with_self_host = json!({
        "groupId": GROUP_ID,
        "hostCall": SELF_UID32,
        "fromId": PEER_UID32,
        "uidN": PEER_UIN
    });
    assert!(
        !is_self_originated_call_event(&peer_group_invite_with_self_host, SELF_UIN, SELF_UID32, true),
        "peer invite into group with self hostCall must not be suppressed"
    );
    assert!(!should_ignore_incoming_voip_control(
        "group_request",
        &peer_group_invite_with_self_host,
        false,
        false,
        SELF_UIN,
        SELF_UID32,
    ));

    let non_group_host_only = json!({ "hostCall": SELF_UID32 });
    assert!(
        !is_self_originated_call_event(&non_group_host_only, SELF_UIN, SELF_UID32, false),
        "hostCall fallback applies only to group events"
    );

    let empty_fields = json!({ "uidN": "", "uidFrom": "", "fromId": "", "callerId": "" });
    assert!(!is_self_originated_call_event(&empty_fields, "", "", true));
    assert!(!is_self_originated_call_event(&empty_fields, "   ", "  ", false));
    assert!(!should_ignore_incoming_voip_control(
        "request",
        &empty_fields,
        false,
        false,
        "",
        "",
    ));

    for other_act in [
        "ring_ring",
        "group_ring_ring",
        "end_call",
        "cancel",
        "group_end_call",
        "group_cancel",
        "group_broadcast",
        "unknown",
    ] {
        assert!(
            !should_ignore_incoming_voip_control(
                other_act,
                &json!({ "uidN": SELF_UIN, "uidFrom": SELF_UID32 }),
                false,
                true,
                SELF_UIN,
                SELF_UID32,
            ),
            "unrelated action {other_act} must return false"
        );
    }
}

#[test]
fn dismissed_or_ended_call_id_blocks_replayed_request() {
    let peer_direct = json!({
        "callId": 4201,
        "uidN": PEER_UIN,
        "uidFrom": PEER_UID32,
        "uidTo": SELF_UID32
    });
    let peer_group = json!({
        "callId": 4202,
        "groupId": GROUP_ID,
        "uidN": PEER_UIN,
        "fromId": PEER_UID32,
        "hostCall": PEER_UID32,
        "uidTo": SELF_UID32
    });

    for (act, payload) in [("request", &peer_direct), ("group_request", &peer_group)] {
        assert!(should_ignore_incoming_voip_control(
            act,
            payload,
            false,
            true,
            SELF_UIN,
            SELF_UID32,
        ));
        assert!(should_ignore_incoming_voip_control(
            act,
            payload,
            true,
            true,
            SELF_UIN,
            SELF_UID32,
        ));
        assert!(!should_ignore_incoming_voip_control(
            act,
            payload,
            false,
            false,
            SELF_UIN,
            SELF_UID32,
        ));
    }

    for other_act in [
        "ring_ring",
        "end_call",
        "cancel",
        "group_end_call",
        "group_cancel",
    ] {
        assert!(!should_ignore_incoming_voip_control(
            other_act,
            &peer_direct,
            false,
            true,
            SELF_UIN,
            SELF_UID32,
        ));
    }
}

#[tokio::test]
async fn bridge_outgoing_phone_call_never_emits_incoming_call() {
    let (bridge, rx) = make_test_bridge(true);
    let ts = fresh_ts_ms();
    let media_params = serde_json::to_string(&json!({
        "sessId": "phone-outgoing-sess",
        "extendData": "{\"callType\":0}",
        "rtpIP": "127.0.0.1:4200"
    }))
    .expect("serialize params");

    let outgoing_events = vec![
        json!({
            "act_type": "voip",
            "act": "answer",
            "data": {
                "callId": 5001,
                "status": 5,
                "uidN": PEER_UIN,
                "uidFrom": PEER_UID32
            }
        }),
        json!({
            "act_type": "voip",
            "act": "answer",
            "data": {
                "callId": 5001,
                "status": 0,
                "uidN": PEER_UIN,
                "uidFrom": PEER_UID32,
                "params": media_params
            }
        }),
        json!({
            "act_type": "voip",
            "act": "answer",
            "data": {
                "callId": 5002,
                "status": 3,
                "uidN": PEER_UIN,
                "uidFrom": PEER_UID32,
                "params": media_params
            }
        }),
        json!({
            "act_type": "voip",
            "act": "group_answer",
            "data": {
                "callId": 5003,
                "status": 0,
                "uidN": PEER_UIN,
                "fromId": PEER_UID32,
                "extraData": "{\"status\":0}",
                "params": media_params
            }
        }),
        json!({
            "act_type": "voip",
            "act": "request",
            "data": {
                "callId": 5004,
                "uidN": SELF_UIN,
                "uidFrom": SELF_UID32,
                "uidTo": PEER_UID32,
                "ts": ts,
                "params": media_params
            }
        }),
        json!({
            "act_type": "voip",
            "act": "request",
            "data": {
                "callId": 5005,
                "uidFrom": 200002,
                "uidTo": PEER_UID32,
                "ts": ts
            }
        }),
        json!({
            "act_type": "voip",
            "act": "group_request",
            "data": {
                "callId": 5006,
                "groupId": GROUP_ID,
                "fromId": SELF_UID32,
                "hostCall": SELF_UID32,
                "ts": ts
            }
        }),
    ];

    for ev in outgoing_events {
        bridge.handle_control_event(ev);
    }

    let events = drain_events_for(&rx, Duration::from_millis(120)).await;
    assert_eq!(
        count_incoming_calls(&events),
        0,
        "outgoing phone call signals must never emit GuiEvent::IncomingCall"
    );
}

#[tokio::test]
async fn bridge_real_peer_incoming_call_emits_incoming_call() {
    let (bridge, rx) = make_test_bridge(false);
    let ts = fresh_ts_ms();

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "request",
        "data": {
            "callId": 5101,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "uidTo": SELF_UID32,
            "Dname": "Peer Caller",
            "ts": ts
        }
    }));

    let ev = wait_for_event(&rx, Duration::from_secs(2), |ev| {
        matches!(ev, GuiEvent::IncomingCall { .. })
    })
    .await
    .expect("expected GuiEvent::IncomingCall for peer invite");

    match ev {
        GuiEvent::IncomingCall {
            call_id,
            caller_id,
            caller_name,
            is_video,
            is_group,
        } => {
            assert_eq!(call_id, 5101);
            assert_eq!(caller_id, PEER_UIN);
            assert_eq!(caller_name, "Peer Caller");
            assert!(!is_video);
            assert!(!is_group);
        }
        _ => unreachable!(),
    }
}

#[tokio::test]
async fn bridge_answered_on_mobile_dismisses_and_blocks_replay_and_out_of_order_answer() {
    let (bridge, rx) = make_test_bridge(false);
    let ts = fresh_ts_ms();

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "request",
        "data": {
            "callId": 5201,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "uidTo": SELF_UID32,
            "Dname": "Peer Caller",
            "ts": ts
        }
    }));
    assert!(
        wait_for_event(&rx, Duration::from_secs(2), |ev| {
            matches!(ev, GuiEvent::IncomingCall { call_id: 5201, .. })
        })
        .await
        .is_some(),
        "initial peer invite should emit IncomingCall"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "answer",
        "data": {
            "callId": 5201,
            "status": 0,
            "uidN": SELF_UIN,
            "uidFrom": SELF_UID32
        }
    }));
    assert!(
        wait_for_event(&rx, Duration::from_secs(2), |ev| {
            matches!(ev, GuiEvent::CallStateChanged(s) if s == "free")
        })
        .await
        .is_some(),
        "answering on mobile should emit CallStateChanged(\"free\")"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "request",
        "data": {
            "callId": 5201,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "uidTo": SELF_UID32,
            "ts": fresh_ts_ms()
        }
    }));
    let replay_events = drain_events_for(&rx, Duration::from_millis(120)).await;
    assert_eq!(
        count_incoming_calls(&replay_events),
        0,
        "replayed request for dismissed callId 5201 must not emit a second IncomingCall"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "answer",
        "data": {
            "callId": 5202,
            "status": 0,
            "uidN": SELF_UIN,
            "uidFrom": SELF_UID32
        }
    }));
    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "request",
        "data": {
            "callId": 5202,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "uidTo": SELF_UID32,
            "ts": fresh_ts_ms()
        }
    }));
    let ooo_events = drain_events_for(&rx, Duration::from_millis(120)).await;
    assert_eq!(
        count_incoming_calls(&ooo_events),
        0,
        "out-of-order self answer before request must suppress delayed request for callId 5202"
    );
}

#[tokio::test]
async fn bridge_group_end_call_non_host_peer_vs_cancel_and_self_leave() {
    let (bridge, rx) = make_test_bridge(false);
    let ts = fresh_ts_ms();

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_request",
        "data": {
            "callId": 6001,
            "groupId": GROUP_ID,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "hostCall": PEER_UID32,
            "uidTo": SELF_UID32,
            "groupName": "Test Group",
            "ts": ts
        }
    }));
    assert!(
        wait_for_event(&rx, Duration::from_secs(2), |ev| {
            matches!(ev, GuiEvent::IncomingCall { call_id: 6001, is_group: true, .. })
        })
        .await
        .is_some(),
        "initial group invite should emit IncomingCall"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_answer",
        "data": {
            "callId": 6001,
            "groupId": GROUP_ID,
            "fromId": PEER2_UID32,
            "status": 0
        }
    }));
    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_end_call",
        "data": {
            "callId": 6001,
            "groupId": GROUP_ID,
            "fromId": PEER2_UID32,
            "hostCall": PEER_UID32
        }
    }));
    let active_after_leave = drain_events_for(&rx, Duration::from_millis(120)).await;
    assert!(
        !active_after_leave
            .iter()
            .any(|ev| matches!(ev, GuiEvent::CallStateChanged(s) if s == "free")),
        "single non-host peer leaving must keep active group call alive"
    );
    assert!(
        active_after_leave
            .iter()
            .any(|ev| matches!(ev, GuiEvent::StatusUpdate(msg) if msg.contains(PEER2_UID32))),
        "expected status update noting peer {PEER2_UID32} left"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_cancel",
        "data": {
            "callId": 6001,
            "groupId": GROUP_ID,
            "fromId": PEER_UID32,
            "hostCall": PEER_UID32
        }
    }));
    assert!(
        wait_for_event(&rx, Duration::from_secs(2), |ev| {
            matches!(ev, GuiEvent::CallStateChanged(s) if s == "free")
        })
        .await
        .is_some(),
        "group_cancel must terminate active group call"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_request",
        "data": {
            "callId": 6001,
            "groupId": GROUP_ID,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "hostCall": PEER_UID32,
            "uidTo": SELF_UID32,
            "ts": fresh_ts_ms()
        }
    }));
    let canceled_replay = drain_events_for(&rx, Duration::from_millis(120)).await;
    assert_eq!(
        count_incoming_calls(&canceled_replay),
        0,
        "group_cancel must block subsequent group_request replay for callId 6001"
    );

    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_end_call",
        "data": {
            "callId": 6002,
            "groupId": GROUP_ID,
            "fromId": PEER2_UID32,
            "hostCall": PEER_UID32
        }
    }));
    bridge.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_request",
        "data": {
            "callId": 6002,
            "groupId": GROUP_ID,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "hostCall": PEER_UID32,
            "uidTo": SELF_UID32,
            "groupName": "Subsequent Group",
            "ts": fresh_ts_ms()
        }
    }));
    assert!(
        wait_for_event(&rx, Duration::from_secs(2), |ev| {
            matches!(ev, GuiEvent::IncomingCall { call_id: 6002, is_group: true, .. })
        })
        .await
        .is_some(),
        "non-host group_end_call when idle must not block subsequent group_request for callId 6002"
    );

    let (bridge_self_leave, rx_self_leave) = make_test_bridge(false);
    bridge_self_leave.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_end_call",
        "data": {
            "callId": 6003,
            "groupId": GROUP_ID,
            "fromId": SELF_UID32,
            "hostCall": PEER_UID32
        }
    }));
    bridge_self_leave.handle_control_event(json!({
        "act_type": "voip",
        "act": "group_request",
        "data": {
            "callId": 6003,
            "groupId": GROUP_ID,
            "uidN": PEER_UIN,
            "uidFrom": PEER_UID32,
            "hostCall": PEER_UID32,
            "uidTo": SELF_UID32,
            "ts": fresh_ts_ms()
        }
    }));
    let self_leave_replay = drain_events_for(&rx_self_leave, Duration::from_millis(120)).await;
    assert_eq!(
        count_incoming_calls(&self_leave_replay),
        0,
        "self group_end_call must block subsequent group_request replay for callId 6003"
    );
}
