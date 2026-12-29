//! Regression tests for Issue #407 English localization across conversation list,
//! message previews, chat header, status banners, delivery receipts, and right sidebar.

use zalo_rust::gui::{sanitize_sidebar_preview_text_for_lang, UiLang};

fn contains_vietnamese_diacritic(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c,
            'à'..='á'
                | 'â'
                | 'ã'
                | 'è'..='é'
                | 'ê'
                | 'ì'..='í'
                | 'ò'..='ó'
                | 'ô'
                | 'õ'
                | 'ù'..='ú'
                | 'ý'
                | 'ă'
                | 'đ'
                | 'ĩ'
                | 'ũ'
                | 'ơ'
                | 'ư'
                | 'À'..='Á'
                | 'Â'
                | 'Ã'
                | 'È'..='É'
                | 'Ê'
                | 'Ì'..='Í'
                | 'Ò'..='Ó'
                | 'Ô'
                | 'Õ'
                | 'Ù'..='Ú'
                | 'Ý'
                | 'Ă'
                | 'Đ'
                | 'Ĩ'
                | 'Ũ'
                | 'Ơ'
                | 'Ư'
                | '\u{1EA0}'..='\u{1EF9}'
        )
    })
}

#[test]
fn english_localization_covers_previews_header_banners_receipts_and_drawer() {
    let vi = UiLang::Vi;
    let en = UiLang::En;

    let static_pairs: [(&str, &str, &str, &str); 54] = [
        (
            vi.preview_hidden_locked(),
            en.preview_hidden_locked(),
            "Cuộc trò chuyện đã ẩn · Nhập PIN để mở",
            "Hidden conversation · Enter PIN to open",
        ),
        (
            vi.preview_group_chat(),
            en.preview_group_chat(),
            "Nhóm trò chuyện",
            "Group chat",
        ),
        (
            vi.preview_no_messages(),
            en.preview_no_messages(),
            "Chưa có tin nhắn",
            "No messages yet",
        ),
        (
            vi.preview_recalled(),
            en.preview_recalled(),
            "Tin nhắn đã được thu hồi",
            "Message recalled",
        ),
        (
            vi.preview_recalled_prefix(),
            en.preview_recalled_prefix(),
            "[Đã thu hồi]",
            "[Recalled]",
        ),
        (vi.preview_you_prefix(), en.preview_you_prefix(), "Bạn:", "You:"),
        (vi.preview_photo(), en.preview_photo(), "Hình ảnh", "Photo"),
        (vi.preview_link(), en.preview_link(), "Liên kết", "Link"),
        (vi.preview_sticker(), en.preview_sticker(), "Nhãn dán", "Sticker"),
        (vi.preview_emoticon(), en.preview_emoticon(), "Biểu cảm", "Emoticon"),
        (vi.badge_cloud(), en.badge_cloud(), "Đám mây", "Cloud"),
        (vi.badge_system(), en.badge_system(), "Hệ thống", "System"),
        (vi.badge_yours(), en.badge_yours(), "Của bạn", "You"),
        (vi.badge_group(), en.badge_group(), "Nhóm", "Group"),
        (vi.badge_friend(), en.badge_friend(), "Bạn bè", "Friends"),
        (
            vi.badge_incoming_friend(),
            en.badge_incoming_friend(),
            "Chờ đồng ý kết bạn",
            "Friend request",
        ),
        (
            vi.badge_outgoing_friend(),
            en.badge_outgoing_friend(),
            "Đã gửi lời mời",
            "Request sent",
        ),
        (vi.badge_stranger(), en.badge_stranger(), "Người lạ", "Stranger"),
        (vi.badge_checking(), en.badge_checking(), "Đang kiểm tra…", "Checking…"),
        (
            vi.header_loading_members(),
            en.header_loading_members(),
            "👥 Đang tải thành viên…",
            "👥 Loading members…",
        ),
        (
            vi.header_cloud_subtitle(),
            en.header_cloud_subtitle(),
            "Lưu trữ đám mây cá nhân",
            "Personal cloud storage",
        ),
        (
            vi.header_system_subtitle(),
            en.header_system_subtitle(),
            "Tài khoản hệ thống · Official Account",
            "System account · Official Account",
        ),
        (
            vi.header_self_subtitle(),
            en.header_self_subtitle(),
            "Tin nhắn cá nhân",
            "Personal messages",
        ),
        (
            vi.header_friend_status(),
            en.header_friend_status(),
            "Đã kết bạn",
            "Friends",
        ),
        (
            vi.header_incoming_friend_subtitle(),
            en.header_incoming_friend_subtitle(),
            "Đã gửi lời mời kết bạn cho bạn",
            "Sent you a friend request",
        ),
        (
            vi.header_outgoing_friend_subtitle(),
            en.header_outgoing_friend_subtitle(),
            "Đã gửi lời mời kết bạn · Chờ đồng ý",
            "Friend request sent · Pending",
        ),
        (
            vi.header_stranger_subtitle(),
            en.header_stranger_subtitle(),
            "Người lạ · Chưa kết bạn trên Zalo",
            "Stranger · Not friends on Zalo",
        ),
        (
            vi.header_direct_chat_subtitle(),
            en.header_direct_chat_subtitle(),
            "Trò chuyện cá nhân",
            "Direct chat",
        ),
        (
            vi.header_view_group_members_tooltip(),
            en.header_view_group_members_tooltip(),
            "Xem thông tin và thành viên nhóm",
            "View group info and members",
        ),
        (vi.btn_accept_friend(), en.btn_accept_friend(), "Đồng ý kết bạn", "Accept"),
        (vi.btn_reject_friend(), en.btn_reject_friend(), "Từ chối", "Decline"),
        (vi.btn_undo_friend(), en.btn_undo_friend(), "Hủy lời mời", "Cancel request"),
        (vi.btn_add_friend(), en.btn_add_friend(), "Kết bạn", "Add friend"),
        (vi.msg_sending(), en.msg_sending(), "Đang gửi…", "Sending…"),
        (vi.msg_send_failed(), en.msg_send_failed(), "Lỗi gửi", "Failed"),
        (vi.msg_seen(), en.msg_seen(), "Đã xem", "Seen"),
        (vi.msg_delivered(), en.msg_delivered(), "Đã nhận", "Delivered"),
        (vi.msg_edited_tag(), en.msg_edited_tag(), "(đã sửa)", "(edited)"),
        (
            vi.msg_recalled_preserved(),
            en.msg_recalled_preserved(),
            "Đã thu hồi (giữ lại)",
            "Recalled (preserved)",
        ),
        (vi.msg_sender_you(), en.msg_sender_you(), "Bạn", "You"),
        (vi.drawer_group_info(), en.drawer_group_info(), "Thông tin nhóm", "Group info"),
        (
            vi.drawer_conversation_info(),
            en.drawer_conversation_info(),
            "Thông tin hội thoại",
            "Conversation info",
        ),
        (vi.drawer_close_tooltip(), en.drawer_close_tooltip(), "Đóng", "Close"),
        (
            vi.drawer_rename_tooltip(),
            en.drawer_rename_tooltip(),
            "Đổi tên gợi nhớ",
            "Edit alias",
        ),
        (vi.btn_save(), en.btn_save(), "Lưu", "Save"),
        (
            vi.drawer_group_active(),
            en.drawer_group_active(),
            "Nhóm đang hoạt động",
            "Active group",
        ),
        (
            vi.drawer_system_subtitle(),
            en.drawer_system_subtitle(),
            "Tài khoản hệ thống · OA",
            "System account · OA",
        ),
        (
            vi.drawer_self_subtitle(),
            en.drawer_self_subtitle(),
            "Tài khoản của bạn",
            "Your account",
        ),
        (
            vi.drawer_incoming_friend(),
            en.drawer_incoming_friend(),
            "📩 Đã gửi lời mời kết bạn cho bạn",
            "📩 Sent you a friend request",
        ),
        (
            vi.drawer_outgoing_friend(),
            en.drawer_outgoing_friend(),
            "⏳ Đã gửi lời mời kết bạn",
            "⏳ Friend request sent",
        ),
        (
            vi.drawer_stranger_subtitle(),
            en.drawer_stranger_subtitle(),
            "Người lạ · Chưa kết bạn",
            "Stranger · Not friends",
        ),
        (
            vi.drawer_checking_friend(),
            en.drawer_checking_friend(),
            "Đang kiểm tra kết bạn…",
            "Checking friendship…",
        ),
        (vi.drawer_pill_sync(), en.drawer_pill_sync(), "Đồng bộ", "Sync"),
        (vi.drawer_pill_mark(), en.drawer_pill_mark(), "Đánh dấu", "Mark"),
    ];

    for (actual_vi, actual_en, expected_vi, expected_en) in static_pairs {
        assert_eq!(actual_vi, expected_vi);
        assert_eq!(actual_en, expected_en);
        assert!(
            !contains_vietnamese_diacritic(actual_en),
            "English label must not contain Vietnamese diacritics: {actual_en}"
        );
    }

    let drawer_section_pairs = [
        (vi.drawer_pill_saved(), en.drawer_pill_saved(), "Đã lưu", "Saved"),
        (vi.drawer_board_group(), en.drawer_board_group(), "Bảng tin nhóm", "Group board"),
        (
            vi.drawer_board_conversation(),
            en.drawer_board_conversation(),
            "Bảng tin hội thoại",
            "Conversation board",
        ),
        (vi.drawer_reminders(), en.drawer_reminders(), "Danh sách nhắc hẹn", "Reminders"),
        (vi.drawer_media_section(), en.drawer_media_section(), "Ảnh/Video", "Photos/Videos"),
        (
            vi.drawer_media_empty(),
            en.drawer_media_empty(),
            "Chưa có Ảnh/Video được chia sẻ trong hội thoại này",
            "No photos or videos shared in this conversation yet",
        ),
        (vi.drawer_files_section(), en.drawer_files_section(), "File", "Files"),
        (
            vi.drawer_files_empty(),
            en.drawer_files_empty(),
            "Chưa có File được chia sẻ trong hội thoại này",
            "No files shared in this conversation yet",
        ),
        (vi.drawer_links_section(), en.drawer_links_section(), "Link", "Links"),
        (
            vi.drawer_links_empty(),
            en.drawer_links_empty(),
            "Chưa có Link được chia sẻ trong hội thoại này",
            "No links shared in this conversation yet",
        ),
        (vi.drawer_view_all(), en.drawer_view_all(), "Xem tất cả", "View all"),
        (vi.drawer_collapse(), en.drawer_collapse(), "Thu gọn", "Collapse"),
        (
            vi.drawer_security_section(),
            en.drawer_security_section(),
            "Thiết lập bảo mật",
            "Privacy & Security",
        ),
        (
            vi.drawer_disappearing_messages(),
            en.drawer_disappearing_messages(),
            "Tin nhắn tự xóa",
            "Disappearing messages",
        ),
        (
            vi.drawer_disappearing_admin_only(),
            en.drawer_disappearing_admin_only(),
            "Chỉ dành cho trưởng nhóm",
            "Group admins only",
        ),
        (vi.drawer_disappearing_off(), en.drawer_disappearing_off(), "Không tự xóa", "Off"),
        (
            vi.drawer_hide_conversation(),
            en.drawer_hide_conversation(),
            "Ẩn trò chuyện",
            "Hide conversation",
        ),
        (
            vi.drawer_automation_section(),
            en.drawer_automation_section(),
            "Tự động hóa & Script",
            "Automation & Scripts",
        ),
        (vi.drawer_report(), en.drawer_report(), "Báo xấu", "Report"),
        (
            vi.drawer_delete_history(),
            en.drawer_delete_history(),
            "Xoá lịch sử trò chuyện",
            "Delete chat history",
        ),
    ];

    for (actual_vi, actual_en, expected_vi, expected_en) in drawer_section_pairs {
        assert_eq!(actual_vi, expected_vi);
        assert_eq!(actual_en, expected_en);
        assert!(
            !contains_vietnamese_diacritic(actual_en),
            "English label must not contain Vietnamese diacritics: {actual_en}"
        );
    }

    assert!(!contains_vietnamese_diacritic(en.msg_edited_tooltip()));
    assert!(!contains_vietnamese_diacritic(en.drawer_pill_sync_tooltip()));
    assert!(!contains_vietnamese_diacritic(en.drawer_pill_mark_tooltip()));
    assert!(!contains_vietnamese_diacritic(en.drawer_pill_saved_tooltip()));
}

#[test]
fn dynamic_formatters_and_quick_actions_localize_cleanly() {
    let vi = UiLang::Vi;
    let en = UiLang::En;

    assert_eq!(vi.pinned_count_full(1), "Đã ghim (1)");
    assert_eq!(en.pinned_count_full(1), "Pinned (1)");
    assert_eq!(vi.pinned_count_short(1), "Ghim (1)");
    assert_eq!(en.pinned_count_short(1), "Pin (1)");

    assert_eq!(vi.preview_you("Hình ảnh"), "Bạn: Hình ảnh");
    assert_eq!(en.preview_you("Photo"), "You: Photo");
    assert_eq!(vi.typing_indicator(Some("Alice")), "✍ Alice đang soạn thảo…");
    assert_eq!(en.typing_indicator(Some("Alice")), "✍ Alice is typing…");
    assert_eq!(en.typing_indicator(None), "✍ Typing…");

    assert_eq!(vi.header_group_members(12), "👥 12 thành viên");
    assert_eq!(en.header_group_members(12), "👥 12 members");
    assert_eq!(
        vi.banner_not_friends("Cloud Storage"),
        "Bạn và Cloud Storage chưa là bạn bè trên Zalo"
    );
    assert_eq!(
        en.banner_not_friends("Cloud Storage"),
        "You and Cloud Storage are not friends on Zalo"
    );
    assert_eq!(
        en.banner_incoming_friend("Alice"),
        "Alice sent you a friend request"
    );
    assert_eq!(
        en.banner_outgoing_friend("Bob"),
        "Friend request sent to Bob · Pending"
    );

    assert_eq!(vi.drawer_action_mute(false), ("Tắt thông", "báo"));
    assert_eq!(en.drawer_action_mute(false), ("Mute", "alerts"));
    assert_eq!(vi.drawer_action_mute(true), ("Bật", "thông báo"));
    assert_eq!(en.drawer_action_mute(true), ("Unmute", "alerts"));
    assert_eq!(vi.drawer_action_pin(true), ("Bỏ ghim", "hội thoại"));
    assert_eq!(en.drawer_action_pin(true), ("Unpin", "chat"));
    assert_eq!(vi.drawer_action_pin(false), ("Ghim hội", "thoại"));
    assert_eq!(en.drawer_action_pin(false), ("Pin", "chat"));
    assert_eq!(vi.drawer_action_add_member(), ("Thêm", "thành viên"));
    assert_eq!(en.drawer_action_add_member(), ("Add", "members"));
    assert_eq!(vi.drawer_action_profile(), ("Xem hồ sơ", "& Nhật ký"));
    assert_eq!(en.drawer_action_profile(), ("Profile", "& Activity"));
    assert_eq!(vi.drawer_action_manage_or_sync(false), ("Đồng bộ", "lịch sử"));
    assert_eq!(en.drawer_action_manage_or_sync(false), ("Sync", "history"));
    assert_eq!(vi.drawer_action_manage_or_sync(true), ("Quản lý", "nhóm"));
    assert_eq!(en.drawer_action_manage_or_sync(true), ("Manage", "group"));

    assert_eq!(vi.drawer_notes_pins_polls(0, 0), "Ghi chú, ghim, bình chọn");
    assert_eq!(en.drawer_notes_pins_polls(0, 0), "Notes, pins, polls");
    assert_eq!(vi.drawer_notes_pins_polls(2, 0), "Ghi chú, ghim (2), bình chọn");
    assert_eq!(en.drawer_notes_pins_polls(2, 0), "Notes, pins (2), polls");
    assert_eq!(vi.drawer_notes_pins_polls(0, 3), "Ghi chú, ghim, bình chọn (3)");
    assert_eq!(en.drawer_notes_pins_polls(0, 3), "Notes, pins, polls (3)");
    assert_eq!(vi.drawer_notes_pins_polls(2, 3), "Ghi chú, ghim (2), bình chọn (3)");
    assert_eq!(en.drawer_notes_pins_polls(2, 3), "Notes, pins (2), polls (3)");

    assert_eq!(vi.drawer_disappearing_active(3600), "Đang bật (3600 giây)");
    assert_eq!(en.drawer_disappearing_active(3600), "Enabled (3600s)");
}

#[test]
fn sidebar_preview_and_online_status_localize_in_english_and_preserve_vietnamese() {
    let vi = UiLang::Vi;
    let en = UiLang::En;

    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Hình ảnh]", vi), "Hình ảnh");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Hình ảnh]", en), "Photo");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Hình ảnh] sunset", vi), "Ảnh: sunset");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Hình ảnh] sunset", en), "Photo: sunset");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Nhãn dán]", vi), "Nhãn dán");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Nhãn dán]", en), "Sticker");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[^123^]", en), "Sticker");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Tập tin] report.pdf", vi), "Tệp: report.pdf");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Tập tin] report.pdf", en), "File: report.pdf");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Liên kết]", vi), "Liên kết");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Liên kết]", en), "Link");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Đã thu hồi] hello", vi), "[Đã thu hồi] hello");
    assert_eq!(sanitize_sidebar_preview_text_for_lang("[Đã thu hồi] hello", en), "[Recalled] hello");
    assert_eq!(
        sanitize_sidebar_preview_text_for_lang("[Tin nhắn đã thu hồi]", en),
        "Message recalled"
    );

    assert_eq!(vi.localize_online_status("Đang hoạt động"), "Đang hoạt động");
    assert_eq!(en.localize_online_status("Đang hoạt động"), "Active now");
    assert_eq!(vi.localize_online_status("Vừa mới truy cập"), "Vừa mới truy cập");
    assert_eq!(en.localize_online_status("Vừa mới truy cập"), "Active just now");
    assert_eq!(en.localize_online_status("Truy cập 5 phút trước"), "Active 5m ago");
    assert_eq!(en.localize_online_status("Truy cập 2 giờ trước"), "Active 2h ago");
    assert_eq!(en.localize_online_status("Truy cập 3 ngày trước"), "Active 3d ago");

    assert_eq!(
        en.header_friend_with_online(&en.localize_online_status("Vừa mới truy cập")),
        "Friends · Active just now"
    );
    assert_eq!(
        vi.header_friend_with_online(&vi.localize_online_status("Vừa mới truy cập")),
        "Đã kết bạn · Vừa mới truy cập"
    );
}
