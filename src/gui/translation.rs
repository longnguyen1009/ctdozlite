//! One consent per native preview. No result is attached to a message or saved to disk.
use super::{WorkerCmd, ZaloGuiApp, WORKER_TX};
use crate::chat::{self, ChatMessage, Thread};
use crate::media_resources::RequestGeneration;
use crate::message_model::{DeliveryState, MessageKind};
use eframe::egui;
use tokio::sync::oneshot;

const LANGUAGES: &[&str] = &["vi", "en", "zh", "ja", "ko", "fr", "es", "de", "ru"];

pub(super) fn eligible(m: &ChatMessage) -> bool {
    let text = m.text.trim();
    m.kind == MessageKind::Text && !m.is_outgoing && m.ts > 0
        && !m.id.is_empty() && m.id.bytes().all(|b| b.is_ascii_digit()) && m.id != "0"
        && !matches!(m.delivery, DeliveryState::Failed | DeliveryState::Pending | DeliveryState::DeliveryUnknown)
        && !chat::is_hidden_deleted_or_empty_message(m) && !chat::is_vanished_message(m)
        && !text.is_empty() && m.text.len() <= 450
        && !super::messages::is_system_notice_message(m)
        && !super::messages::is_zalo_file_or_video_message(m)
        && !super::messages::is_zalo_photo_message(m)
        && !m.text.chars().any(|c| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
        && !text.starts_with('[') && !text.contains("//") && !text.contains('@')
        && crate::citilap_bridge::message_copy_allowed(text)
        && text.chars().filter(|c| c.is_numeric()).count() < 6
        && !m.text.chars().any(|c| c.is_control() && c != '\n')
        && m.reply_to_id.is_none() && m.reply_to_text.is_none() && m.link_url.is_none()
        && m.sticker_id.is_none() && m.location.is_none() && m.media_group.is_none()
        && m.oa_card.is_none() && m.photo_original_url.is_none() && m.backup_media_ref.is_none()
        && m.resolved_mention_uids.is_empty() && m.link_title.is_none() && m.link_desc.is_none()
        && m.link_thumb.is_none() && m.link_src.is_none() && m.reply_to_thumb.is_none()
        && m.backup_local_id.is_none() && m.text_effect.is_none()
}

#[derive(PartialEq)]
struct Source {
    uin: String,
    epoch: u64,
    thread: String,
    id: String,
    timestamp: i64,
    text: String,
    from: String,
    to: String,
}

impl Source {
    fn capture(
        uin: &str,
        epoch: u64,
        thread: &Thread,
        id: &str,
        from: &str,
        to: &str,
    ) -> Option<Self> {
        if !crate::account_manager::is_safe_uin(uin)
            || thread.id.is_empty()
            || thread.is_group
            || thread.presentation.hidden
            || thread.vanish.is_some()
        {
            return None;
        }
        let mut matches = thread.messages.iter().filter(|m| m.id == id);
        let m = matches.next()?;
        if matches.next().is_some() || !eligible(m) {
            return None;
        }
        let to = to.trim().to_ascii_lowercase();
        let from = if from == "auto" {
            chat::translate_source_for_target(&m.text, &to)?
        } else {
            from
        };
        if !LANGUAGES.contains(&from) || !LANGUAGES.contains(&to.as_str()) || from == to {
            return None;
        }
        Some(Self {
            uin: uin.into(),
            epoch,
            thread: thread.id.clone(),
            id: id.into(),
            timestamp: m.ts,
            text: m.text.clone(),
            from: from.into(),
            to,
        })
    }
}

enum Stage {
    Consent,
    Waiting(oneshot::Receiver<Option<String>>),
    Finished(Option<String>),
}

pub(super) struct Preview {
    source: Source,
    session: RequestGeneration,
    generation: u64,
    stage: Stage,
}

// Only confirm() can create this command. Dropping the dialog closes its own
// receiver, including when another request reuses the same message ID.
pub struct Request {
    pub(super) uin: String,
    pub(super) epoch: u64,
    session: RequestGeneration,
    generation: u64,
    text: String,
    from: String,
    to: String,
    reply: oneshot::Sender<Option<String>>,
}

impl Preview {
    fn new(source: Source, session: RequestGeneration) -> Self {
        Self {
            source,
            generation: session.capture(),
            session,
            stage: Stage::Consent,
        }
    }

    fn current(&self, live: Option<&Source>) -> bool {
        self.session.is_current(self.generation) && live == Some(&self.source)
    }

    fn confirm(&mut self, live: Option<&Source>) -> Option<Request> {
        if !self.current(live) || !matches!(self.stage, Stage::Consent) {
            return None;
        }
        let (reply, rx) = oneshot::channel();
        self.stage = Stage::Waiting(rx);
        Some(Request {
            uin: self.source.uin.clone(),
            epoch: self.source.epoch,
            session: self.session.clone(),
            generation: self.generation,
            text: self.source.text.clone(),
            from: self.source.from.clone(),
            to: self.source.to.clone(),
            reply,
        })
    }

    fn poll(&mut self, live: Option<&Source>) -> bool {
        if !self.current(live) {
            return false;
        }
        if let Stage::Waiting(rx) = &mut self.stage {
            match rx.try_recv() {
                Ok(value) => self.stage = Stage::Finished(value),
                Err(oneshot::error::TryRecvError::Closed) => self.stage = Stage::Finished(None),
                Err(oneshot::error::TryRecvError::Empty) => {}
            }
        }
        true
    }
}

impl Request {
    pub(super) async fn translate(self, authorized: bool) {
        self.run(authorized, mymemory).await;
    }

    async fn run<F: std::future::Future<Output = Option<String>>>(
        self,
        authorized: bool,
        provider: impl FnOnce(String, String, String) -> F,
    ) {
        if !authorized || self.reply.is_closed() || !self.session.is_current(self.generation) {
            return;
        }
        let result = provider(self.text, self.from, self.to).await;
        if self.session.is_current(self.generation) {
            let _ = self.reply.send(result);
        }
    }
}

async fn mymemory(text: String, from: String, to: String) -> Option<String> {
    // Do not share the native authenticated cookie jar. Never forward redirects,
    // format request errors (which include q), or surface provider diagnostics.
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = http
        .get("https://api.mymemory.translated.net/get")
        .query(&[("q", text.as_str()), ("langpair", &format!("{from}|{to}"))])
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = crate::media_resources::read_bounded_response(response, 64 * 1024)
        .await
        .ok()?;
    parse_preview(&bytes, &text)
}

fn parse_preview(bytes: &[u8], text: &str) -> Option<String> {
    let value = serde_json::from_slice(bytes).ok()?;
    chat::parse_mymemory_response(&value, text.trim())
        .ok()
        .filter(|s| s.len() <= 4096)
}

impl ZaloGuiApp {
    fn translation_source(&self, tid: &str, mid: &str, from: &str) -> Option<Source> {
        self.citilap_desk.translation_session()?;
        let thread = self.threads.get(self.selected_thread_index)?;
        let epoch = crate::account_manager::account_epoch();
        if self.app_locked
            || !self.is_logged_in
            || self.account_switch_in_flight
            || self.local_wipe_gen != super::worker::storage_wipe_gen()
            || self.user_uin != crate::account_manager::active_uin()
            || thread.id != tid
            || self.is_thread_hidden(tid, thread.presentation.hidden)
            || self.threads.iter().filter(|t| t.id == tid).count() != 1
        {
            return None;
        }
        Source::capture(
            &self.user_uin,
            epoch,
            thread,
            mid,
            from,
            &self.settings.translate_target,
        )
    }

    pub(super) fn open_translation_preview(&mut self, tid: &str, mid: &str, from: &str) {
        self.translation_preview = None;
        if let (Some(source), Some(session)) = (
            self.translation_source(tid, mid, from),
            self.citilap_desk.translation_session(),
        ) {
            self.translation_preview = Some(Preview::new(source, session));
        } else {
            self.show_toast("Không thể dịch tin này. Kiểm tra quyền, nội dung và cặp ngôn ngữ.");
        }
    }

    pub(super) fn render_translation_preview(&mut self, ctx: &egui::Context) {
        let Some(mut preview) = self.translation_preview.take() else {
            return;
        };
        let s = &preview.source;
        let live = self.translation_source(&s.thread, &s.id, &s.from);
        if !preview.poll(live.as_ref()) {
            return;
        }
        match preview.dialog(ctx) {
            Choice::Close => return,
            Choice::Confirm => {
                let s = &preview.source;
                let live = self.translation_source(&s.thread, &s.id, &s.from);
                let Some(request) = preview.confirm(live.as_ref()) else {
                    return;
                };
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::TranslateMessage(request));
                }
                ctx.request_repaint();
            }
            Choice::Wait => {}
        }
        self.translation_preview = Some(preview);
    }
}

#[derive(PartialEq, Debug)]
enum Choice {
    Close,
    Confirm,
    Wait,
}

impl Preview {
    fn dialog(&self, ctx: &egui::Context) -> Choice {
        let s = &self.source;
        let mut confirm = false;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("native_translation_consent")).show(ctx, |ui| {
            ui.set_max_width(410.0);
            ui.heading(format!("Dịch thử · {} → {}", s.from, s.to));
            ui.label("Tin gốc");
            egui::ScrollArea::vertical().id_salt("source").max_height(140.).show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&s.text).strong()).wrap());
            });
            match &self.stage {
                Stage::Consent => {
                    ui.label("MyMemory là dịch vụ bên ngoài. Nếu đồng ý, nội dung trên và cặp ngôn ngữ sẽ được gửi trong URL HTTPS đến api.mymemory.translated.net. Dịch vụ có thể lưu nội dung và địa chỉ IP. Không gửi thông tin nhạy cảm.");
                    ui.label("Chỉ xem tại đây. Không gửi bản dịch cho khách.");
                    confirm = ui.button("Đồng ý gửi tin này tới MyMemory để dịch").clicked();
                }
                Stage::Waiting(_) => { ui.label("Đang chờ MyMemory…"); }
                Stage::Finished(Some(text)) => {
                    ui.label("Bản dịch tham khảo · MyMemory");
                    egui::ScrollArea::vertical().max_height(180.).show(ui, |ui| { ui.label(text); });
                }
                Stage::Finished(None) => { ui.label("Không nhận được bản dịch hợp lệ."); }
            }
            close = ui.button(if matches!(self.stage, Stage::Consent) { "Hủy" } else { "Đóng" }).clicked();
        });
        if close || modal.should_close() {
            Choice::Close
        } else if confirm {
            Choice::Confirm
        } else {
            Choice::Wait
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_payload_diagnostics_are_never_previews() {
        for body in [
            "invalid",
            r#"{"responseStatus":403,"responseDetails":"private echo"}"#,
            r#"{"responseStatus":200,"responseData":{"translatedText":"original"}}"#,
            r#"{"responseStatus":200,"responseData":{"translatedText":"MYMEMORY WARNING: private echo"}}"#,
        ] {
            assert!(parse_preview(body.as_bytes(), "original").is_none());
        }
        let ok = br#"{"responseStatus":200,"responseData":{"translatedText":"mock result"}}"#;
        assert_eq!(
            parse_preview(ok, "original").as_deref(),
            Some("mock result")
        );
    }

    fn thread() -> Thread {
        Thread {
            id: "202".into(),
            messages: vec![ChatMessage {
                id: "303".into(),
                ts: 42,
                text: "Example text".into(),
                kind: MessageKind::Text,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn capture(t: &Thread) -> Option<Source> {
        Source::capture("101", 7, t, "303", "en", "vi")
    }

    fn preview(t: &Thread) -> Preview {
        Preview::new(capture(t).unwrap(), RequestGeneration::default())
    }

    #[test]
    fn rejects_unsupported_hidden_recalled_private_and_ambiguous_sources() {
        let mut t = thread();
        for (from, to) in [("en", "en"), ("xx", "vi"), ("en", "xx"), ("en", "")] {
            assert!(Source::capture("101", 7, &t, "303", from, to).is_none());
        }
        t.presentation.hidden = true;
        assert!(capture(&t).is_none());
        t.presentation.hidden = false;
        t.is_group = true;
        assert!(capture(&t).is_none());
        t.is_group = false;
        t.messages.push(t.messages[0].clone());
        assert!(capture(&t).is_none());
        t.messages.pop();
        for kind in [
            MessageKind::System,
            MessageKind::Unknown,
            MessageKind::Recall,
            MessageKind::Delete,
            MessageKind::Photo,
        ] {
            t.messages[0].kind = kind;
            assert!(capture(&t).is_none());
        }
        t.messages[0].kind = MessageKind::Text;
        for text in [
            "[Đã thu hồi] preserved",
            "[Tin nhắn đã thu hồi]",
            chat::VANISH_EXPIRED_TEXT,
            "https://invalid.test",
            "TOKEN=synthetic",
            "test@example.invalid",
            "000 000 000",
            "a\u{200b}b",
            &"x".repeat(451),
        ] {
            t.messages[0].text = text.into();
            assert!(capture(&t).is_none());
        }
        let mut t = thread();
        t.messages[0].reply_to_text = Some("private quote".into());
        assert!(capture(&t).is_none());
        t.messages[0].reply_to_text = None;
        t.messages[0].is_outgoing = true;
        assert!(capture(&t).is_none());
    }

    #[tokio::test]
    async fn consent_dialog_cancel_does_not_request_and_confirmation_is_single_use() {
        let t = thread();
        let mut calls = 0;
        for (button, expected) in [("Hủy", Choice::Close), ("Đồng ý gửi", Choice::Confirm)]
        {
            let ctx = egui::Context::default();
            let mut p = preview(&t);
            let frame = |events| {
                let mut choice = Choice::Wait;
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(900., 800.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| choice = p.dialog(ui.ctx()),
                );
                out.textures_delta.clear();
                let labels: Vec<_> = out
                    .shapes
                    .into_iter()
                    .filter_map(|s| match s.shape {
                        egui::Shape::Text(t) => Some((
                            t.galley.text().to_owned(),
                            t.visual_bounding_rect().center(),
                        )),
                        _ => None,
                    })
                    .collect();
                (choice, labels)
            };
            for _ in 0..3 {
                assert_eq!(frame(vec![]).0, Choice::Wait);
            }
            let (_, labels) = frame(vec![]);
            assert!(labels
                .iter()
                .any(|(s, _)| s.contains("api.mymemory.translated.net")));
            assert!(labels.iter().any(|(s, _)| s == "Example text"));
            let pos = labels
                .iter()
                .find(|(s, _)| s.starts_with(button))
                .unwrap()
                .1;
            let click = |pressed| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]
            };
            frame(click(true));
            let choice = frame(click(false)).0;
            assert_eq!(choice, expected);
            if choice == Choice::Confirm {
                let request = p.confirm(capture(&t).as_ref()).unwrap();
                assert!(p.confirm(capture(&t).as_ref()).is_none());
                request
                    .run(true, |text, from, to| {
                        calls += 1;
                        assert_eq!(
                            (text.as_str(), from.as_str(), to.as_str()),
                            ("Example text", "en", "vi")
                        );
                        async { Some("mock output".to_string()) }
                    })
                    .await;
                assert!(p.poll(capture(&t).as_ref()));
                assert!(
                    matches!(p.stage, Stage::Finished(Some(ref text)) if text == "mock output")
                );
            } else {
                assert_eq!(calls, 0);
            }
        }
        assert_eq!(calls, 1);
        assert_eq!(t.messages[0].text, "Example text");
        assert!(t.messages[0].translation.is_none());
    }

    #[tokio::test]
    async fn queued_request_refuses_revocation_inactive_account_or_closed_preview() {
        for mode in 0..3 {
            let t = thread();
            let mut p = preview(&t);
            let request = p.confirm(capture(&t).as_ref()).unwrap();
            if mode == 0 {
                p.session.cancel();
            }
            if mode == 1 {
                drop(p);
            }
            request
                .run(mode != 2, |_, _, _| async {
                    panic!("provider must not run")
                })
                .await;
        }
    }

    #[tokio::test]
    async fn rechecks_source_before_consent_and_before_render() {
        let t = thread();
        let mut other = thread();
        other.id = "999".into();
        let mut edited = thread();
        edited.messages[0].text = "edited".into();
        let mut recalled = thread();
        recalled.messages[0].kind = MessageKind::Recall;
        for live in [
            None,
            capture(&other),
            capture(&edited),
            capture(&recalled),
            Source::capture("404", 7, &t, "303", "en", "vi"),
            Source::capture("101", 8, &t, "303", "en", "vi"),
            Source::capture("101", 7, &t, "303", "en", "ja"),
        ] {
            let mut p = preview(&t);
            assert!(p.confirm(live.as_ref()).is_none());
            let request = p.confirm(capture(&t).as_ref()).unwrap();
            request
                .run(true, |_, _, _| async { Some("stale".into()) })
                .await;
            assert!(!p.poll(live.as_ref()));
        }
    }

    #[tokio::test]
    async fn out_of_order_completion_after_reopening_same_message_is_discarded() {
        let t = thread();
        let mut first = preview(&t);
        let old = first.confirm(capture(&t).as_ref()).unwrap();
        let (started, entered) = oneshot::channel();
        let (finish, delayed) = oneshot::channel();
        let task = tokio::spawn(old.run(true, |_, _, _| async move {
            started.send(()).unwrap();
            delayed.await.unwrap();
            Some("old".into())
        }));
        entered.await.unwrap();
        drop(first);
        let mut second = preview(&t);
        let request = second.confirm(capture(&t).as_ref()).unwrap();
        request
            .run(true, |_, _, _| async { Some("new".into()) })
            .await;
        finish.send(()).unwrap();
        task.await.unwrap();
        assert!(second.poll(capture(&t).as_ref()));
        assert!(matches!(second.stage, Stage::Finished(Some(ref text)) if text == "new"));
        second.session.cancel();
        assert!(!second.poll(capture(&t).as_ref()));
    }
}
