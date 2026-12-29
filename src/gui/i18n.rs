//! UI language localization helpers (`UiLang`) for Vietnamese and English views.

/// Supported interface display languages stored in `AppSettings.language`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLang {
    Vi,
    En,
}

impl UiLang {
    /// Parses a persisted or user-selected language string into a [`UiLang`].
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "english" | "en" | "en-us" | "en_us" | "en-gb" | "en_gb" => Self::En,
            _ => Self::Vi,
        }
    }

    /// Returns the canonical serialized setting label (`"Tiếng Việt"` or `"English"`).
    pub const fn canonical_setting(self) -> &'static str {
        match self {
            Self::Vi => "Tiếng Việt",
            Self::En => "English",
        }
    }

    /// Returns `true` when English mode is active.
    pub const fn is_english(self) -> bool {
        matches!(self, Self::En)
    }

    /// Selects between Vietnamese (`vi`) and English (`en`) literals.
    pub const fn pick<'a>(self, vi: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Vi => vi,
            Self::En => en,
        }
    }

    pub const fn settings_title(self) -> &'static str {
        self.pick("Cài đặt", "Settings")
    }

    pub const fn settings_logout(self) -> &'static str {
        self.pick("Đăng xuất", "Log out")
    }

    pub const fn settings_logout_tooltip(self) -> &'static str {
        self.pick(
            "Đăng xuất khỏi tài khoản Zalo hiện tại",
            "Sign out of the current Zalo account",
        )
    }

    pub const fn settings_tab_general(self) -> &'static str {
        self.pick("Cài đặt chung", "General")
    }

    pub const fn settings_tab_account(self) -> &'static str {
        self.pick("Tài khoản", "Account")
    }

    pub const fn settings_header_account(self) -> &'static str {
        self.pick("Quản lý tài khoản", "Account Management")
    }

    pub const fn settings_tab_privacy(self) -> &'static str {
        self.pick("Quyền riêng tư", "Privacy")
    }

    pub const fn settings_tab_appearance(self) -> &'static str {
        self.pick("Giao diện", "Appearance")
    }

    pub const fn settings_tab_notifications(self) -> &'static str {
        self.pick("Thông báo", "Notifications")
    }

    pub const fn settings_tab_messages(self) -> &'static str {
        self.pick("Tin nhắn", "Messages")
    }

    pub const fn settings_tab_utilities(self) -> &'static str {
        self.pick("Tiện ích", "Utilities")
    }

    pub const fn settings_tab_sync(self) -> &'static str {
        self.pick("Đồng bộ tin nhắn", "Message Sync")
    }

    pub const fn settings_tab_data_storage(self) -> &'static str {
        self.pick("Quản lý dữ liệu", "Data & Storage")
    }

    pub const fn settings_tab_update(self) -> &'static str {
        self.pick("Cập nhật", "Updates")
    }

    pub const fn nav_messages(self) -> &'static str {
        self.pick("Tin nhắn", "Messages")
    }

    pub fn nav_contacts_tooltip(self, direct_cnt: usize, group_cnt: usize) -> String {
        match self {
            Self::Vi => format!("Danh bạ ({direct_cnt} bạn bè · {group_cnt} nhóm)"),
            Self::En => format!("Contacts ({direct_cnt} friends · {group_cnt} groups)"),
        }
    }

    pub const fn nav_cloud(self) -> &'static str {
        self.pick("Cloud của tôi", "My Cloud")
    }

    pub const fn nav_feed(self) -> &'static str {
        self.pick("Tường nhà / Nhật ký bạn bè", "Moments & Feed")
    }

    pub fn nav_settings_tooltip(self, version: &str, update_version: Option<&str>) -> String {
        match (self, update_version) {
            (Self::Vi, Some(new_ver)) => {
                format!("Cài đặt Zalo (🚀 Có bản cập nhật mới v{new_ver})")
            }
            (Self::En, Some(new_ver)) => {
                format!("Zalo Settings (🚀 Update available: v{new_ver})")
            }
            (Self::Vi, None) => format!("Cài đặt Zalo (v{version})"),
            (Self::En, None) => format!("Zalo Settings (v{version})"),
        }
    }

    pub const fn search_conversations_hint(self) -> &'static str {
        self.pick("Tìm kiếm", "Search")
    }

    pub const fn search_conversations_tooltip(self) -> &'static str {
        self.pick(
            "Tìm kiếm hội thoại & Tra cứu SĐT",
            "Search conversations & Phone lookup",
        )
    }

    pub const fn filter_all(self) -> &'static str {
        self.pick("Tất cả", "All")
    }

    pub const fn filter_priority(self) -> &'static str {
        self.pick("Ưu tiên", "Focused")
    }

    pub const fn filter_other(self) -> &'static str {
        self.pick("Khác", "Other")
    }

    pub const fn filter_direct(self) -> &'static str {
        self.pick("Cá nhân", "Direct")
    }

    pub const fn filter_groups(self) -> &'static str {
        self.pick("Nhóm", "Groups")
    }

    pub const fn filter_strangers(self) -> &'static str {
        self.pick("Người lạ", "Strangers")
    }

    pub const fn composer_send(self) -> &'static str {
        self.pick("Gửi", "Send")
    }

    pub fn composer_placeholder(self, name: &str, is_group: bool) -> String {
        match (self, is_group) {
            (Self::Vi, true) => format!("Nhắn tin tới {name} (gõ @ để nhắc tên)…"),
            (Self::Vi, false) => format!("Nhắn tin tới {name}…"),
            (Self::En, true) => format!("Message {name} (type @ to mention)…"),
            (Self::En, false) => format!("Message {name}…"),
        }
    }

    pub const fn profile_active(self) -> &'static str {
        self.pick("Đang hoạt động", "Active")
    }

    pub const fn profile_signed_in_accounts(self) -> &'static str {
        self.pick("Tài khoản đã đăng nhập", "Signed-in accounts")
    }

    pub const fn sync_center_title(self) -> &'static str {
        self.pick("Đồng bộ tin nhắn", "Message Sync")
    }

    pub const fn sync_from_phone_title(self) -> &'static str {
        self.pick("Đồng bộ từ điện thoại", "Sync from Phone")
    }

    pub const fn sync_start_btn(self) -> &'static str {
        self.pick("Bắt đầu đồng bộ", "Start Sync")
    }

    pub const fn sync_groups_cloud_title(self) -> &'static str {
        self.pick("Đồng bộ Nhóm & Cloud của tôi", "Sync Groups & My Cloud")
    }

    pub const fn sync_groups_cloud_btn(self) -> &'static str {
        self.pick("Đồng bộ Nhóm & Cloud", "Sync Groups & Cloud")
    }

    pub const fn sync_refresh_list_btn(self) -> &'static str {
        self.pick("Làm mới danh sách", "Refresh List")
    }

    pub const fn sync_open_settings_btn(self) -> &'static str {
        self.pick(
            "Mở Cài đặt đồng bộ & Nhập sao lưu…",
            "Open Sync Settings & Import Backup…",
        )
    }

    // ── Conversation List & Message Previews ──

    pub fn pinned_count_full(self, count: usize) -> String {
        match self {
            Self::Vi => format!("Đã ghim ({count})"),
            Self::En => format!("Pinned ({count})"),
        }
    }

    pub fn pinned_count_short(self, count: usize) -> String {
        match self {
            Self::Vi => format!("Ghim ({count})"),
            Self::En => format!("Pin ({count})"),
        }
    }

    pub const fn preview_hidden_locked(self) -> &'static str {
        self.pick(
            "Cuộc trò chuyện đã ẩn · Nhập PIN để mở",
            "Hidden conversation · Enter PIN to open",
        )
    }

    pub fn typing_indicator(self, who: Option<&str>) -> String {
        match self {
            Self::Vi => {
                let w = who.unwrap_or("Đang");
                format!("✍ {w} đang soạn thảo…")
            }
            Self::En => match who {
                Some(w) if !w.is_empty() => format!("✍ {w} is typing…"),
                _ => "✍ Typing…".to_string(),
            },
        }
    }

    pub const fn preview_group_chat(self) -> &'static str {
        self.pick("Nhóm trò chuyện", "Group chat")
    }

    pub const fn preview_no_messages(self) -> &'static str {
        self.pick("Chưa có tin nhắn", "No messages yet")
    }

    pub const fn preview_recalled(self) -> &'static str {
        self.pick("Tin nhắn đã được thu hồi", "Message recalled")
    }

    pub const fn preview_recalled_prefix(self) -> &'static str {
        self.pick("[Đã thu hồi]", "[Recalled]")
    }

    pub const fn preview_you_prefix(self) -> &'static str {
        self.pick("Bạn:", "You:")
    }

    pub fn preview_you(self, body: &str) -> String {
        match self {
            Self::Vi => format!("Bạn: {body}"),
            Self::En => format!("You: {body}"),
        }
    }

    pub const fn preview_photo(self) -> &'static str {
        self.pick("Hình ảnh", "Photo")
    }

    pub fn preview_photo_caption(self, rest: &str) -> String {
        match self {
            Self::Vi => format!("Ảnh: {rest}"),
            Self::En => format!("Photo: {rest}"),
        }
    }

    pub fn preview_file_caption(self, rest: &str) -> String {
        match self {
            Self::Vi => format!("Tệp: {rest}"),
            Self::En => format!("File: {rest}"),
        }
    }

    pub const fn preview_link(self) -> &'static str {
        self.pick("Liên kết", "Link")
    }

    pub fn preview_link_caption(self, rest: &str) -> String {
        match self {
            Self::Vi => format!("Liên kết: {rest}"),
            Self::En => format!("Link: {rest}"),
        }
    }

    pub const fn preview_sticker(self) -> &'static str {
        self.pick("Nhãn dán", "Sticker")
    }

    pub const fn preview_emoticon(self) -> &'static str {
        self.pick("Biểu cảm", "Emoticon")
    }

    // ── Online Status Localization ──

    pub fn localize_online_status(self, raw: &str) -> String {
        let trimmed = raw.trim();
        if !self.is_english() || trimmed.is_empty() {
            return trimmed.to_string();
        }
        if trimmed == "Đang hoạt động" {
            return "Active now".to_string();
        }
        if trimmed == "Vừa mới truy cập" {
            return "Active just now".to_string();
        }
        if let Some(rest) = trimmed.strip_prefix("Truy cập ") {
            if let Some(n) = rest.strip_suffix(" phút trước") {
                return format!("Active {n}m ago");
            }
            if let Some(n) = rest.strip_suffix(" giờ trước") {
                return format!("Active {n}h ago");
            }
            if let Some(n) = rest.strip_suffix(" ngày trước") {
                return format!("Active {n}d ago");
            }
        }
        trimmed.to_string()
    }

    // ── Chat Header & Status Banners ──

    pub const fn badge_cloud(self) -> &'static str {
        self.pick("Đám mây", "Cloud")
    }

    pub const fn badge_system(self) -> &'static str {
        self.pick("Hệ thống", "System")
    }

    pub const fn badge_yours(self) -> &'static str {
        self.pick("Của bạn", "You")
    }

    pub const fn badge_group(self) -> &'static str {
        self.pick("Nhóm", "Group")
    }

    pub const fn badge_friend(self) -> &'static str {
        self.pick("Bạn bè", "Friends")
    }

    pub const fn badge_incoming_friend(self) -> &'static str {
        self.pick("Chờ đồng ý kết bạn", "Friend request")
    }

    pub const fn badge_outgoing_friend(self) -> &'static str {
        self.pick("Đã gửi lời mời", "Request sent")
    }

    pub const fn badge_stranger(self) -> &'static str {
        self.pick("Người lạ", "Stranger")
    }

    pub const fn badge_checking(self) -> &'static str {
        self.pick("Đang kiểm tra…", "Checking…")
    }

    pub fn header_group_members(self, count: usize) -> String {
        match self {
            Self::Vi => format!("👥 {count} thành viên"),
            Self::En => format!("👥 {count} members"),
        }
    }

    pub const fn header_loading_members(self) -> &'static str {
        self.pick("👥 Đang tải thành viên…", "👥 Loading members…")
    }

    pub const fn header_cloud_subtitle(self) -> &'static str {
        self.pick("Lưu trữ đám mây cá nhân", "Personal cloud storage")
    }

    pub const fn header_system_subtitle(self) -> &'static str {
        self.pick(
            "Tài khoản hệ thống · Official Account",
            "System account · Official Account",
        )
    }

    pub const fn header_self_subtitle(self) -> &'static str {
        self.pick("Tin nhắn cá nhân", "Personal messages")
    }

    pub const fn header_friend_status(self) -> &'static str {
        self.pick("Đã kết bạn", "Friends")
    }

    pub fn header_friend_with_online(self, online_lbl: &str) -> String {
        match self {
            Self::Vi => format!("Đã kết bạn · {online_lbl}"),
            Self::En => format!("Friends · {online_lbl}"),
        }
    }

    pub const fn header_incoming_friend_subtitle(self) -> &'static str {
        self.pick(
            "Đã gửi lời mời kết bạn cho bạn",
            "Sent you a friend request",
        )
    }

    pub const fn header_outgoing_friend_subtitle(self) -> &'static str {
        self.pick(
            "Đã gửi lời mời kết bạn · Chờ đồng ý",
            "Friend request sent · Pending",
        )
    }

    pub const fn header_stranger_subtitle(self) -> &'static str {
        self.pick(
            "Người lạ · Chưa kết bạn trên Zalo",
            "Stranger · Not friends on Zalo",
        )
    }

    pub const fn header_direct_chat_subtitle(self) -> &'static str {
        self.pick("Trò chuyện cá nhân", "Direct chat")
    }

    pub const fn header_view_group_members_tooltip(self) -> &'static str {
        self.pick(
            "Xem thông tin và thành viên nhóm",
            "View group info and members",
        )
    }

    pub fn banner_incoming_friend(self, name: &str) -> String {
        match self {
            Self::Vi => format!("{name} đã gửi lời mời kết bạn cho bạn"),
            Self::En => format!("{name} sent you a friend request"),
        }
    }

    pub fn banner_outgoing_friend(self, name: &str) -> String {
        match self {
            Self::Vi => format!("Đã gửi lời mời kết bạn tới {name} · Đang chờ đồng ý"),
            Self::En => format!("Friend request sent to {name} · Pending"),
        }
    }

    pub fn banner_not_friends(self, name: &str) -> String {
        match self {
            Self::Vi => format!("Bạn và {name} chưa là bạn bè trên Zalo"),
            Self::En => format!("You and {name} are not friends on Zalo"),
        }
    }

    pub const fn btn_accept_friend(self) -> &'static str {
        self.pick("Đồng ý kết bạn", "Accept")
    }

    pub const fn btn_reject_friend(self) -> &'static str {
        self.pick("Từ chối", "Decline")
    }

    pub const fn btn_undo_friend(self) -> &'static str {
        self.pick("Hủy lời mời", "Cancel request")
    }

    pub const fn btn_add_friend(self) -> &'static str {
        self.pick("Kết bạn", "Add friend")
    }

    // ── Delivery Receipts & Message Status ──

    pub const fn msg_sending(self) -> &'static str {
        self.pick("Đang gửi…", "Sending…")
    }

    pub const fn msg_send_failed(self) -> &'static str {
        self.pick("Lỗi gửi", "Failed")
    }

    pub const fn msg_seen(self) -> &'static str {
        self.pick("Đã xem", "Seen")
    }

    pub const fn msg_delivered(self) -> &'static str {
        self.pick("Đã nhận", "Delivered")
    }

    pub const fn msg_edited_tag(self) -> &'static str {
        self.pick("(đã sửa)", "(edited)")
    }

    pub const fn msg_edited_tooltip(self) -> &'static str {
        self.pick(
            "Tin này đã được sửa (thu hồi + gửi lại). Mở menu chuột phải → Xem lịch sử sửa.",
            "This message was edited (recalled and re-sent). Right-click → View edit history.",
        )
    }

    pub const fn msg_recalled_preserved(self) -> &'static str {
        self.pick("Đã thu hồi (giữ lại)", "Recalled (preserved)")
    }

    pub const fn msg_sender_you(self) -> &'static str {
        self.pick("Bạn", "You")
    }

    // ── Right Sidebar (Conversation Info Drawer) ──

    pub const fn drawer_group_info(self) -> &'static str {
        self.pick("Thông tin nhóm", "Group info")
    }

    pub const fn drawer_conversation_info(self) -> &'static str {
        self.pick("Thông tin hội thoại", "Conversation info")
    }

    pub const fn drawer_close_tooltip(self) -> &'static str {
        self.pick("Đóng", "Close")
    }

    pub const fn drawer_rename_tooltip(self) -> &'static str {
        self.pick("Đổi tên gợi nhớ", "Edit alias")
    }

    pub const fn btn_save(self) -> &'static str {
        self.pick("Lưu", "Save")
    }

    pub const fn drawer_group_active(self) -> &'static str {
        self.pick("Nhóm đang hoạt động", "Active group")
    }

    pub const fn drawer_system_subtitle(self) -> &'static str {
        self.pick("Tài khoản hệ thống · OA", "System account · OA")
    }

    pub const fn drawer_self_subtitle(self) -> &'static str {
        self.pick("Tài khoản của bạn", "Your account")
    }

    pub const fn drawer_incoming_friend(self) -> &'static str {
        self.pick(
            "📩 Đã gửi lời mời kết bạn cho bạn",
            "📩 Sent you a friend request",
        )
    }

    pub const fn drawer_outgoing_friend(self) -> &'static str {
        self.pick("⏳ Đã gửi lời mời kết bạn", "⏳ Friend request sent")
    }

    pub const fn drawer_stranger_subtitle(self) -> &'static str {
        self.pick("Người lạ · Chưa kết bạn", "Stranger · Not friends")
    }

    pub const fn drawer_checking_friend(self) -> &'static str {
        self.pick("Đang kiểm tra kết bạn…", "Checking friendship…")
    }

    pub const fn drawer_action_mute(self, muted: bool) -> (&'static str, &'static str) {
        match (self, muted) {
            (Self::Vi, true) => ("Bật", "thông báo"),
            (Self::Vi, false) => ("Tắt thông", "báo"),
            (Self::En, true) => ("Unmute", "alerts"),
            (Self::En, false) => ("Mute", "alerts"),
        }
    }

    pub const fn drawer_action_pin(self, pinned: bool) -> (&'static str, &'static str) {
        match (self, pinned) {
            (Self::Vi, true) => ("Bỏ ghim", "hội thoại"),
            (Self::Vi, false) => ("Ghim hội", "thoại"),
            (Self::En, true) => ("Unpin", "chat"),
            (Self::En, false) => ("Pin", "chat"),
        }
    }

    pub const fn drawer_action_add_member(self) -> (&'static str, &'static str) {
        match self {
            Self::Vi => ("Thêm", "thành viên"),
            Self::En => ("Add", "members"),
        }
    }

    pub const fn drawer_action_profile(self) -> (&'static str, &'static str) {
        match self {
            Self::Vi => ("Xem hồ sơ", "& Nhật ký"),
            Self::En => ("Profile", "& Activity"),
        }
    }

    pub const fn drawer_action_manage_or_sync(
        self,
        is_group: bool,
    ) -> (&'static str, &'static str) {
        match (self, is_group) {
            (Self::Vi, true) => ("Quản lý", "nhóm"),
            (Self::Vi, false) => ("Đồng bộ", "lịch sử"),
            (Self::En, true) => ("Manage", "group"),
            (Self::En, false) => ("Sync", "history"),
        }
    }

    pub const fn drawer_pill_sync(self) -> &'static str {
        self.pick("Đồng bộ", "Sync")
    }

    pub const fn drawer_pill_sync_tooltip(self) -> &'static str {
        self.pick(
            "Đồng bộ lại lịch sử hội thoại",
            "Re-sync conversation history",
        )
    }

    pub const fn drawer_pill_mark(self) -> &'static str {
        self.pick("Đánh dấu", "Mark")
    }

    pub const fn drawer_pill_mark_tooltip(self) -> &'static str {
        self.pick(
            "Lọc tin nhắn đã đánh dấu trong hội thoại",
            "Filter starred messages in this conversation",
        )
    }

    pub const fn drawer_pill_saved(self) -> &'static str {
        self.pick("Đã lưu", "Saved")
    }

    pub const fn drawer_pill_saved_tooltip(self) -> &'static str {
        self.pick("Xem danh sách tin đã lưu", "View saved messages")
    }

    pub const fn drawer_board_group(self) -> &'static str {
        self.pick("Bảng tin nhóm", "Group board")
    }

    pub const fn drawer_board_conversation(self) -> &'static str {
        self.pick("Bảng tin hội thoại", "Conversation board")
    }

    pub const fn drawer_reminders(self) -> &'static str {
        self.pick("Danh sách nhắc hẹn", "Reminders")
    }

    pub fn drawer_notes_pins_polls(self, pins: usize, polls: usize) -> String {
        match (self, pins, polls) {
            (Self::Vi, 0, 0) => "Ghi chú, ghim, bình chọn".to_string(),
            (Self::Vi, p, 0) => format!("Ghi chú, ghim ({p}), bình chọn"),
            (Self::Vi, 0, q) => format!("Ghi chú, ghim, bình chọn ({q})"),
            (Self::Vi, p, q) => format!("Ghi chú, ghim ({p}), bình chọn ({q})"),
            (Self::En, 0, 0) => "Notes, pins, polls".to_string(),
            (Self::En, p, 0) => format!("Notes, pins ({p}), polls"),
            (Self::En, 0, q) => format!("Notes, pins, polls ({q})"),
            (Self::En, p, q) => format!("Notes, pins ({p}), polls ({q})"),
        }
    }

    pub const fn drawer_media_section(self) -> &'static str {
        self.pick("Ảnh/Video", "Photos/Videos")
    }

    pub const fn drawer_media_empty(self) -> &'static str {
        self.pick(
            "Chưa có Ảnh/Video được chia sẻ trong hội thoại này",
            "No photos or videos shared in this conversation yet",
        )
    }

    pub const fn drawer_files_section(self) -> &'static str {
        self.pick("File", "Files")
    }

    pub const fn drawer_files_empty(self) -> &'static str {
        self.pick(
            "Chưa có File được chia sẻ trong hội thoại này",
            "No files shared in this conversation yet",
        )
    }

    pub const fn drawer_links_section(self) -> &'static str {
        self.pick("Link", "Links")
    }

    pub const fn drawer_links_empty(self) -> &'static str {
        self.pick(
            "Chưa có Link được chia sẻ trong hội thoại này",
            "No links shared in this conversation yet",
        )
    }

    pub const fn drawer_view_all(self) -> &'static str {
        self.pick("Xem tất cả", "View all")
    }

    pub const fn drawer_collapse(self) -> &'static str {
        self.pick("Thu gọn", "Collapse")
    }

    pub const fn drawer_security_section(self) -> &'static str {
        self.pick("Thiết lập bảo mật", "Privacy & Security")
    }

    pub const fn drawer_disappearing_messages(self) -> &'static str {
        self.pick("Tin nhắn tự xóa", "Disappearing messages")
    }

    pub fn drawer_disappearing_active(self, secs: i64) -> String {
        match self {
            Self::Vi => format!("Đang bật ({secs} giây)"),
            Self::En => format!("Enabled ({secs}s)"),
        }
    }

    pub const fn drawer_disappearing_admin_only(self) -> &'static str {
        self.pick("Chỉ dành cho trưởng nhóm", "Group admins only")
    }

    pub const fn drawer_disappearing_off(self) -> &'static str {
        self.pick("Không tự xóa", "Off")
    }

    pub const fn drawer_hide_conversation(self) -> &'static str {
        self.pick("Ẩn trò chuyện", "Hide conversation")
    }

    pub const fn drawer_automation_section(self) -> &'static str {
        self.pick("Tự động hóa & Script", "Automation & Scripts")
    }

    pub const fn drawer_report(self) -> &'static str {
        self.pick("Báo xấu", "Report")
    }

    pub const fn drawer_delete_history(self) -> &'static str {
        self.pick("Xoá lịch sử trò chuyện", "Delete chat history")
    }
}
