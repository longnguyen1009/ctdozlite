window.CTD_GITHUB_ISSUES = {
  "fetchedAt": "2026-12-29T06:37:32Z",
  "repo": "ctdoteam1110/ctdozlite",
  "totalIssues": 205,
  "totalPrs": 229,
  "codeContributors": [
    {
      "login": "TIPC1110",
      "commits": 304,
      "mergedPrs": 19
    },
    {
      "login": "minhngoc2512",
      "commits": 14,
      "mergedPrs": 14
    },
    {
      "login": "Leoaxo098",
      "commits": 26,
      "mergedPrs": 10
    },
    {
      "login": "thuongtin",
      "commits": 19,
      "mergedPrs": 10
    },
    {
      "login": "GrootTheDeveloper",
      "commits": 10,
      "mergedPrs": 8
    },
    {
      "login": "nbzezo",
      "commits": 1,
      "mergedPrs": 8
    },
    {
      "login": "ziq3",
      "commits": 7,
      "mergedPrs": 7
    },
    {
      "login": "cypherdo37",
      "commits": 0,
      "mergedPrs": 6
    },
    {
      "login": "hoanglong149",
      "commits": 0,
      "mergedPrs": 6
    },
    {
      "login": "ngxccc",
      "commits": 15,
      "mergedPrs": 5
    },
    {
      "login": "michaelphung-03",
      "commits": 5,
      "mergedPrs": 5
    },
    {
      "login": "thanhtrieunguyen",
      "commits": 5,
      "mergedPrs": 5
    },
    {
      "login": "cuongdm75",
      "commits": 4,
      "mergedPrs": 5
    },
    {
      "login": "gr219",
      "commits": 16,
      "mergedPrs": 4
    },
    {
      "login": "khanh-clumsy",
      "commits": 4,
      "mergedPrs": 4
    },
    {
      "login": "hotamago",
      "commits": 3,
      "mergedPrs": 3
    },
    {
      "login": "NamGTitm",
      "commits": 3,
      "mergedPrs": 3
    },
    {
      "login": "teexiii",
      "commits": 3,
      "mergedPrs": 3
    },
    {
      "login": "thetommylong",
      "commits": 3,
      "mergedPrs": 3
    },
    {
      "login": "trungdev05",
      "commits": 3,
      "mergedPrs": 3
    },
    {
      "login": "bangpham9706",
      "commits": 2,
      "mergedPrs": 2
    },
    {
      "login": "JayChauhan2",
      "commits": 2,
      "mergedPrs": 2
    },
    {
      "login": "Keinamvy",
      "commits": 31,
      "mergedPrs": 1
    },
    {
      "login": "NguyenThoaizippro",
      "commits": 2,
      "mergedPrs": 1
    },
    {
      "login": "al-global-tech",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "binyangzhu000-sudo",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "Fin12n",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "khonloi",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "mvanhorn",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "nguyenphivn",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "TraiNguyenVan",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "vuhuymicrosoft-bot",
      "commits": 1,
      "mergedPrs": 1
    },
    {
      "login": "ducseul",
      "commits": 0,
      "mergedPrs": 1
    },
    {
      "login": "quangnguyenn98",
      "commits": 0,
      "mergedPrs": 1
    },
    {
      "login": "thanhdo1110",
      "commits": 27,
      "mergedPrs": 0
    }
  ],
  "issues": [
    {
      "number": 442,
      "title": "docs: Cập nhật phiên bản trên trang chủ ctdozlite.ctdo.net (đề xuất tự động fetch từ GitHub Releases)",
      "state": "CLOSED",
      "createdAt": "2026-12-28T11:52:42Z",
      "closedAt": "2026-12-28T16:25:25Z",
      "labels": [],
      "author": {
        "login": "dueule452-oss",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nHiện tại trang chủ https://ctdozlite.ctdo.net/ vẫn đang hiển thị và trỏ link tải về bản cũ (`v0.1.9` và `v0.1.9-beta.4`), trong khi trên GitHub Releases đã có bản `v0.2.0` và `v0.2.1-beta3`.\n\n### Proposal\n\n- Cập nhật lại số phiên bản và link tải mới nhất trên trang chủ `ctdozlite.ctdo.net`.\n- Cho trang web tự động lấy thông tin từ **GitHub Releases API** (hoặc tự động build/deploy qua GitHub Actions mỗi khi có release mới) để phiên bản và link tải luôn đồng bộ, tránh phải sửa tay.\n\n### Evidence\n\n_No response_\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered: Cập nhật phiê"
    },
    {
      "number": 441,
      "title": "bug: Lỗi giao diện menu chuột phải (tràn khung, trùng mục nhắc hẹn và dư dòng kẻ)",
      "state": "CLOSED",
      "createdAt": "2026-12-28T10:51:56Z",
      "closedAt": "2026-12-28T16:25:24Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "dueule452-oss",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n1. Hệ điều hành: Windows 11 26H2 (build 26300.10253)\n2. Phiên bản ctdozlite: 0.2.1-beta3\n3. Chế độ chạy: GUI (--gui)\n## Mô tả lỗi\nKhi chuột phải vào tin nhắn file gần cuối khung chat, menu ngữ cảnh gặp 3 lỗi giao diện (như ảnh đính kèm):\n\n1. **Menu bị tràn xuống dưới:** Menu mở đè lên thanh công cụ và ô nhập tin nhắn thay vì tự động đẩy lên trên.\n2. **Trùng tùy chọn nhắc hẹn:** Hiển thị đồng thời 2 mục có chức năng tương tự nhau là **Nhắc tôi về tin này** và **Hẹn giờ / Nhắc hẹn**.\n3. **Dư đường kẻ ngang:** Xuất hiện 2 đường kẻ phân cách nằm sát nhau ngay phía trên mục cuối cùng "
    },
    {
      "number": 440,
      "title": "bug: Ô nhập mật khẩu màn hình khoá bị giãn quá to",
      "state": "CLOSED",
      "createdAt": "2026-12-28T10:34:37Z",
      "closedAt": "2026-12-28T16:25:24Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "dueule452-oss",
        "name": "",
        "is_bot": false
      },
      "body": "### Môi trường\n- Hệ điều hành: Windows 11 26H2 (build 26300.10253)\n- Phiên bản `ctdozlite`: 0.2.1-beta3\n- Chế độ chạy: GUI (`--gui`)\n### Mô tả lỗi\n- Ở màn hình **Ứng dụng đang khoá**, ô nhập **Mật khẩu mở khoá** bị giãn chiều cao quá lớn (như ảnh đính kèm), làm giao diện bị trống và mất cân đối.\n- **Kỳ vọng:** Ô nhập mật khẩu chỉ nên cao 1 dòng tiêu chuẩn, vừa với chữ và nút \"Hiện\".\n\n<img width=\"1275\" height=\"875\" alt=\"{97EF29DF-8189-429D-9789-978B4E776419}\" src=\"https://github.com/user-attachments/assets/6c215ce5-4cde-4bac-bae7-628b2ef82b06\" />"
    },
    {
      "number": 436,
      "title": "fix(endpoints): Zalo CDN đổi domain ở hop redirect (dlfl.vn → flchat.vn) làm beta3 tải/xem trước lỗi dù đã có PR #364",
      "state": "CLOSED",
      "createdAt": "2026-12-28T05:12:23Z",
      "closedAt": "2026-12-28T06:01:07Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows\n- **Phiên bản `ctdozlite`:** `v0.2.1-beta3` (đã chứa PR #364)\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. Mở một hội thoại có file đính kèm PDF do người khác gửi trực tiếp, file nằm trên shard `file-stal-17.dlfl.vn`.\n2. Bấm **Tải xuống** trên bubble file, hoặc bấm **Xem trước**.\n3. Quan sát thông báo lỗi.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:**\n  - Tải xuống báo: `Lỗi lưu tập tin: Lỗi kết nối khi tải tập tin: error following redirect`\n  - Xem trước báo trên bubble: `Lỗi: Không thể tải tập tin: lỗi mạng không xác định`\n  - Đây không phải lỗi "
    },
    {
      "number": 435,
      "title": "bug: Khung trích dẫn trả lời (reply quote) không hiện con trỏ click và bấm hay bị nuốt không nhảy tới tin nhắn gốc",
      "state": "CLOSED",
      "createdAt": "2026-12-28T04:16:24Z",
      "closedAt": "2026-12-28T14:18:24Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 Home Single Language (Build 26300)\n- **Phiên bản `ctdozlite`:** `v0.2.1-beta3`\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở một cuộc trò chuyện cá nhân (1-1) hoặc nhóm có tin nhắn trả lời trích dẫn (reply quote).\n2. Di chuột vào khung trích dẫn ở phía trên bong bóng tin nhắn.\n3. Bấm chuột trái vào khung trích dẫn để nhảy đến tin nhắn gốc (thử bấm vào tên người gửi, nội dung trích dẫn, phần nền của khung quote và vạch dọc màu xanh bên trái).\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:**\n  - Di chuột vào khung trích dẫn hiện con trỏ c"
    },
    {
      "number": 434,
      "title": "bug: Bấm nút bỏ ghim tin nhắn (chat 1-1 & nhóm) gỡ ngay lập tức, không có hộp thoại xác nhận",
      "state": "CLOSED",
      "createdAt": "2026-12-28T04:06:50Z",
      "closedAt": "2026-12-28T14:18:24Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 Home Single Language (Build 26300)\n- **Phiên bản `ctdozlite`:** `v0.2.1-beta3`\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở một cuộc trò chuyện cá nhân (1-1) hoặc nhóm có ít nhất 1 tin nhắn đã ghim.\n2. Bấm vào nút `X` bỏ ghim trên thanh banner ghim trên cùng (rất sát nút `+N` mở danh sách ghim), nút `X` trong danh sách ghim mở rộng, hoặc chọn **\"Bỏ ghim tin nhắn\"** trong menu chuột phải của tin nhắn.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Tin nhắn bị bỏ ghim **ngay lập tức** và gửi `WorkerCmd::PinMessage { pin: false }` lên s"
    },
    {
      "number": 433,
      "title": "bug: Tắt hẳn app mở lại thì tin nhắn đã đọc bị báo chưa đọc lại và bắn trùng thông báo (duplicate notification)",
      "state": "CLOSED",
      "createdAt": "2026-12-28T04:05:20Z",
      "closedAt": "2026-12-28T14:18:23Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 Home Single Language (Build 26300)\n- **Phiên bản `ctdozlite`:** `v0.2.1-beta3`\n- **Chế độ chạy:** GUI (`--gui`)\n- **Cấu hình liên quan (`app_settings.json`):** `block_seen: false`, `enable_notifications: true`, `use_windows_native_toast: true`, `tray_bubble_mode: \"full\"`\n\n## Các bước tái hiện\n1. Mở `ctdozlite` bản GUI, đọc tin nhắn mới trong một số hội thoại/nhóm (trạng thái chưa đọc trên giao diện đã về 0).\n2. Tắt hẳn ứng dụng (Quit / End task) rồi mở lại.\n3. Hoặc trong lúc đang dùng app bình thường, chuyển qua lại nhiều hội thoại đông tin nhắn khi"
    },
    {
      "number": 432,
      "title": "bug: Ảnh trong nhóm nhiều tin nhắn tải rất lâu hoặc treo \"Đang tải ảnh...\" (decode fail lặp lại & nghẽn cache/hàng đợi)",
      "state": "CLOSED",
      "createdAt": "2026-12-28T03:55:25Z",
      "closedAt": "2026-12-28T14:18:23Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 Home Single Language (Build 26300)\n- **Phiên bản `ctdozlite`:** `v0.2.1-beta3`\n- **Chế độ chạy:** GUI (`--gui`)\n- **Phụ thuộc ngoài:** Không cài `ffmpeg` (theo README là tùy chọn khi gọi video)\n\n## Các bước tái hiện\n1. Mở `ctdozlite` bản GUI trên Windows chưa cài `ffmpeg`.\n2. Mở một nhóm chat lớn có nhiều tin nhắn và hình ảnh (nhóm gặp lỗi có ~5.676 tin nhắn, ~180+ ảnh, kích thước ảnh ~40–600 KB; nhiều ảnh/sticker đến liên tục).\n3. Cuộn qua lại xem các ảnh trong nhóm hoặc bấm mở xem ảnh HD.\n4. Quan sát tốc độ hiển thị ảnh trong khung chat và log `sy"
    },
    {
      "number": 422,
      "title": "bug(group): Nhóm bị giải tán hoặc bị xóa khỏi nhóm vẫn báo \"Bạn đã rời khỏi nhóm\"",
      "state": "CLOSED",
      "createdAt": "2026-12-28T02:03:21Z",
      "closedAt": "2026-12-28T14:18:22Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "Khi trưởng nhóm giải tán nhóm hoặc xóa người dùng khỏi nhóm, ctdozlite hiện \"Bạn đã rời khỏi nhóm.\" như thể người dùng tự rời. Zalo trên điện thoại báo đúng là nhóm đã giải tán. Theo code, ô soạn tin và các nút gọi của nhóm đó cũng không bị khóa.\n\n### Cách tái hiện\n1. Tài khoản A tạo nhóm có tài khoản B. B đang mở ctdozlite.\n2. A giải tán nhóm, hoặc xóa B khỏi nhóm.\n3. Trên ctdozlite của B, mở nhóm đó.\n\n### Kết quả và kỳ vọng\n| Việc xảy ra | Hiện tại | Kỳ vọng |\n|---|---|---|\n| Trưởng nhóm giải tán nhóm | Bạn đã rời khỏi nhóm. | Nhóm đã được giải tán. |\n| B bị xóa khỏi nhóm | Bạn đã rời khỏi n"
    },
    {
      "number": 421,
      "title": "feat(gui): Tự focus ô nhắn tin khi mở hội thoại",
      "state": "CLOSED",
      "createdAt": "2026-12-28T01:47:49Z",
      "closedAt": "2026-12-28T14:18:21Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "Mở một hội thoại xong chưa gõ được ngay, phải bấm thêm vào ô nhắn tin. Trên desktop, mở hội thoại phần lớn là để nhắn, nên mỗi lần đổi chat lại tốn thêm một cú click.\n\n### Hiện tại\nBấm một hội thoại trong danh sách bên trái rồi gõ phím ngay: ô nhắn tin chưa có con trỏ, chữ vừa gõ không vào ô.\n\n### Đề xuất\nCon trỏ nằm sẵn trong ô nhắn tin, gõ được ngay. Nếu có bản nháp thì gõ tiếp được vào bản nháp.\n\n### Code hiện tại\n- Mỗi hội thoại có [ID ô nhập riêng](https://github.com/ctdoteam1110/ctdozlite/blob/604f31579b39b7dbd20cf913b851b1be16f42a0c/src/gui/workspace.rs#L9143), nên focus ở ô cũ không ch"
    },
    {
      "number": 420,
      "title": "bug: [Linux X11] Sao chép ảnh lớn hơn khoảng 1 MB làm kẹt clipboard, không dán được và có thể treo giao diện khi Ctrl+V",
      "state": "CLOSED",
      "createdAt": "2026-12-28T01:44:46Z",
      "closedAt": "2026-12-28T14:18:21Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "Trên Linux X11, sau khi bấm **Sao chép hình ảnh** với ảnh có PNG lớn hơn khoảng 1 MB, clipboard có thể bị kẹt: không ứng dụng nào dán được ảnh, dù ctdozlite đã báo \"Đã sao chép hình ảnh vào bộ nhớ tạm\". Theo code, nhấn `Ctrl+V` trong ctdozlite lúc này có thể làm treo hẳn cửa sổ. Ảnh nhỏ hơn thì dán được, nhưng bị nhận nhầm là có kèm văn bản.\n\n### Cách tái hiện\n**1. Kẹt clipboard**\n1. Dùng phiên X11 có `xclip` 0.13. Mở một ảnh chụp trong chat, bấm **Sao chép hình ảnh**.\n2. Để một chương trình dùng `arboard` đọc *văn bản* từ clipboard. Chính ctdozlite làm việc này khi nhấn `Ctrl+V`; trình quản l"
    },
    {
      "number": 419,
      "title": "bug: Sidebar hiện giờ tải danh sách nhóm thay cho ngày của tin cuối, nhóm lâu không nhắn vẫn hiện HH:MM",
      "state": "CLOSED",
      "createdAt": "2026-12-28T01:36:44Z",
      "closedAt": "2026-12-28T14:18:20Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "Ở danh sách hội thoại, nhiều nhóm lâu không nhắn vẫn hiện giờ dạng `HH:MM` như thể vừa có tin trong ngày. Trên Zalo mobile, cùng những nhóm đó hiện ngày của tin cuối (từ nhiều tháng tới hơn 2 năm trước).\n\n### Cách tái hiện\n**Trường hợp 1: nhóm chưa có tin nhắn nào trên máy**\n1. Đăng nhập tài khoản có nhóm lâu không hoạt động, chưa đồng bộ được tin nào của nhóm đó về máy.\n2. Để ứng dụng tải danh sách nhóm, rồi kéo sidebar xuống cuối.\n\n**Trường hợp 2: nhóm có tin cũ, nhưng tin chưa nạp vào RAM**\n1. Có nhóm mà tin cuối từ vài ngày trước. `last_message_ts` đã lưu, còn `messages` của hội thoại đang"
    },
    {
      "number": 414,
      "title": "bug & feat(<scope>): Đề xuất và báo cáo lỗi một số thứ",
      "state": "OPEN",
      "createdAt": "2026-12-27T09:56:00Z",
      "closedAt": null,
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 26H2\n- **Phiên bản `ctdozlite`:** v0.2.1 beta2\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện, kết quả thực tế và đề xuất\n1. UI tải file\n- Khi download 1 file, UI thanh thông tin chat lấn xuống rất OCD\n<img width=\"1234\" height=\"12"
    },
    {
      "number": 412,
      "title": "bug: Không tải được tập tin (word, pdf, exel,..)",
      "state": "CLOSED",
      "createdAt": "2026-12-27T02:32:27Z",
      "closedAt": "2026-12-27T16:42:41Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "isntkohjin",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Mint 21.3 (Ubuntu 22.04)\n- **Phiên bản `ctdozlite`:** 0.2.0\n- **Chế độ chạy:** GUI\n## Các bước tái hiện\nTải file trong trò chuyện (word, pdf,excel)\n\n## Kết quả thực tế vs. kỳ vọng\n\n<img width=\"373\" height=\"66\" alt=\"image\" src=\"https://github.com/use"
    },
    {
      "number": 407,
      "title": "bug: incomplete English localization across chat header, right sidebar, message previews, and status labels in v0.2.0",
      "state": "CLOSED",
      "createdAt": "2026-12-26T06:58:34Z",
      "closedAt": "2026-12-27T18:08:40Z",
      "labels": [],
      "author": {
        "login": "Lexus101987",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nIn `ctdozlite v0.2.0`, switching the UI language to English translates the core chrome (top bar title, search box, `Focused / Other / Direct / Groups` filter tabs, message input placeholder, `Send`), but several UI areas—including preview type labels, chat headers, status banners, delivery receipts, and the right-hand info drawer—still fall back to hardcoded Vietnamese strings.\n\n## Environment\n- **App / Version:** `ctdozlite v0.2.0`\n- **OS:** Windows (Desktop GUI)\n- **Language setting:** English\n\n## Steps to Reproduce\n1. Launch `ctdozlite v0.2.0` GUI with English selected in setting"
    },
    {
      "number": 403,
      "title": "bug: Ba công tắc hình nền chat, tin nhắn nhanh và tìm GIF chưa được áp dụng ngoài Cài đặt",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:28:32Z",
      "closedAt": "2026-12-27T18:08:40Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Các công tắc cho phép bật/tắt và mô tả hành vi cụ thể, nhưng trong mã GUI hiện tại không có nơi đọc lựa chọn này để thay đổi giao diện chat.\n\n### Cách kiểm tra\nLần lượt bật rồi tắt từng mục, đóng Cài đặt và quay lại cùng một hội thoại sau mỗi lần. So sánh các vị trí sau:\n\n| Tùy chọn | Thao tác để kiểm tra hiệu lực |\n|---|---|\n| [Giao diện → Dùng ảnh đại diện làm hình nền trò chuyện](https://github.com/ctdoteam1110/ctdozlite/blob/a3bb5ea3e1418f8024f885e03311a2649c0b1d4d/src/gui/modals.rs#L6398-L6417) | Mở chat có ảnh đại diện. Khi bật, ảnh phải được dùng làm nền; khi tắt, trả về nền thường. |\n|"
    },
    {
      "number": 402,
      "title": "bug: Trình xem ảnh kéo ngang ảnh dài và có thể phóng từ 100% lên 150% chỉ sau một nấc cuộn",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:27:46Z",
      "closedAt": "2026-12-26T17:23:27Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "### 1. Ảnh chụp cuộn và hóa đơn bị sai tỉ lệ\nMở một ảnh dọc dài trong chat, thu nhỏ cửa sổ để vùng xem ảnh còn khoảng 800 × 600 điểm. So sánh ở mức vừa khung và khi thu nhỏ bằng nút trừ. Có thể dùng ảnh có một hình tròn để dễ thấy hình bị kéo ngang.\n\n| Kích thước ảnh | Zoom | Kích thước vẽ thực tế | Nếu giữ đúng tỉ lệ với cùng chiều cao |\n|---|---:|---:|---:|\n| 160 × 3200 | 100% | **48 × 564** | 28,2 × 564 |\n| 400 × 2400 | 25% | **48 × 141** | 23,5 × 141 |\n| 1600 × 1200 | 100% | 752 × 564 | 752 × 564 |\n\n[Chiều rộng và chiều cao bị ép tối thiểu 48 độc lập](https://github.com/ctdoteam1110/ctdozl"
    },
    {
      "number": 401,
      "title": "bug: Dán bảng Excel vẫn đính kèm ảnh khi đã chọn “Dạng văn bản” hoặc “Luôn hỏi khi dán”",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:26:58Z",
      "closedAt": "2026-12-27T18:08:39Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Khi clipboard chứa cả văn bản dạng bảng và ảnh của vùng ô, ô soạn tin luôn nhận ảnh. Người dùng không thể sửa phần văn bản vừa dán hoặc chọn cách dán như đã cài đặt.\n\n### Cách tái hiện\n1. Vào **Cài đặt → Tin nhắn → Hiển thị nội dung file Excel**, chọn **Dạng văn bản**.\n2. Sao chép một vùng 2×2 trong Excel (hàng đầu A, B; hàng sau 1, 2) sao cho clipboard có cả chữ phân cách bằng tab và ảnh bitmap.\n3. Nhấn Ctrl+V vào ô soạn trống. Kiểm tra nội dung và số ảnh chờ gửi. Lặp lại với hai lựa chọn còn lại.\n\n### Kết quả kiểm thử\n| Chế độ | Thực tế | Kỳ vọng |\n|---|---|---|\n| Dạng hình ảnh | 1 ảnh, ô ch"
    },
    {
      "number": 400,
      "title": "bug: Xem trước CSV tách một ô nhiều dòng thành hai hàng, làm số tiền rơi khỏi cột Total",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:26:10Z",
      "closedAt": "2026-12-26T16:41:04Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Một ghi chú có xuống dòng trong dấu ngoặc kép khiến bảng xem trước hiển thị sai dữ liệu. Ví dụ dưới đây có hai đơn hàng nhưng lại hiện ba hàng dữ liệu, trong đó số tiền **250** bị ghép vào chữ ở cột đầu tiên.\n\n### Cách tái hiện\nLưu nội dung sau dưới dạng CSV UTF-8, dùng xuống dòng CRLF. Mở tệp đính kèm trong trình xem trước bảng tính của chat.\n\n```csv\nID,Note,Total\n1,\"Line A\nLine B\",250\n2,OK,300\n```\n\n### Kết quả thực tế\n| ID | Note | Total |\n|---|---|---|\n| 1 | Line A | |\n| Line B,250 | | |\n| 2 | OK | 300 |\n\n### Kỳ vọng\nCó 3 hàng tính cả tiêu đề. Hàng ID 1 phải có đủ hai dòng trong cùng ô Note"
    },
    {
      "number": 399,
      "title": "bug: Không có cách tạo Chat Folder đầu tiên khi danh sách thư mục đang trống",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:25:23Z",
      "closedAt": "2026-12-26T17:23:27Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Nút **⚙ Quản lý Chat Folders** chỉ xuất hiện khi đã có ít nhất một thư mục. Tài khoản mới không vào được nơi có nút **Thêm** để tạo thư mục đầu tiên.\n\n### Cách tái hiện\n1. Dùng tài khoản có vài hội thoại nhưng chưa tạo thư mục chat nào. Mở danh sách trò chuyện, để trống ô tìm kiếm.\n2. Tìm nút quản lý thư mục trên thanh lọc, sau đó nhấp phải một hội thoại để thử thêm vào thư mục.\n3. Với tài khoản đã có thư mục, kiểm tra lại sau khi xóa thư mục cuối cùng.\n\n### Thực tế và đối chứng\n- Danh sách rỗng: không dựng hàng thư mục, bao gồm cả nút **⚙**. Menu chuột phải cũng không có **Thêm vào folder**.\n"
    },
    {
      "number": 398,
      "title": "bug: Ô soạn tin xử lý sai Ctrl+Shift+X (gọi cả chụp màn hình) và Shift+Enter khi đang chọn chữ",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:24:09Z",
      "closedAt": "2026-12-26T17:23:26Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Hai thao tác bàn phím trong ô soạn tin cho kết quả khác với mô tả trên giao diện.\n\n### 1. Phím định dạng gọi cả chụp màn hình\n1. Mở một chat, đặt con trỏ vào ô soạn tin. Di chuột lên nút định dạng để xem gợi ý **Định dạng tin nhắn (Ctrl + Shift + X)**.\n2. Nhấn tổ hợp đó một lần.\n\n**Thực tế:** thanh định dạng đổi trạng thái **và** có 1 lần gọi bắt đầu chụp màn hình. Đối chứng: Alt+A gọi chụp đúng 1 lần, không bật định dạng.\n\n**Kỳ vọng:** Ctrl+Shift+X chỉ đóng/mở thanh định dạng. Các phím chụp đã có riêng. [Hai nhánh xử lý cùng nhận phím X](https://github.com/ctdoteam1110/ctdozlite/blob/a3bb5ea3"
    },
    {
      "number": 397,
      "title": "bug: “Xem lịch sử sửa” báo không tìm thấy bản cũ dù đã lưu, giờ chỉnh sửa cũng bị lệch",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:23:23Z",
      "closedAt": "2026-12-26T17:23:26Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Sau khi sửa thành công một tin từ “Old time” thành “New time”, bong bóng có nhãn **(đã sửa)**. Tuy nhiên, nhấp phải → **Xem lịch sử sửa** lại báo “Không tìm thấy bản cũ (có thể DB đã xóa).”\n\n### Cách tái hiện\n1. Chọn một tin văn bản vừa gửi, còn trong thời hạn sửa. Bấm **Sửa**, thay đổi nội dung thật rồi lưu.\n2. Cho cả thao tác thu hồi và gửi mới thành công. Ví dụ tin ban đầu có ID `123`, tin thay thế có ID `456`.\n3. Đợi ghi lịch sử xong. Mở **Xem lịch sử sửa** trên tin mới.\n\n### Kết quả\n- Đã có **1** bản “Old time” dưới ID `123`. Bong bóng đã chuyển sang ID `456` và cửa sổ truy vấn ID này nên"
    },
    {
      "number": 396,
      "title": "bug: Tìm kiếm bỏ sót tin trùng nội dung ở chat khác và không hiện tin khi mở kết quả “from:Lan”",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:22:39Z",
      "closedAt": "2026-12-26T19:00:39Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Có hai trường hợp tìm thấy dữ liệu trong SQLite nhưng người dùng không xem được tin tương ứng.\n\n### 1. Cùng nội dung ở hai hội thoại\n- Chuẩn bị hai chat A và B, mỗi chat có một tin **Meeting** với ID riêng. Cả hai chat có trong danh sách, nhưng chỉ tin của A đang được tải trong bộ nhớ; tin của B nằm trong lịch sử cục bộ.\n- Tìm **Meeting** ở thanh bên trái. SQLite/FTS5 trả về 2 tin nhưng **TIN NHẮN TÌM THẤY** chỉ còn 1 kết quả của A.\n- Đối chứng: đổi tin B thành **Meeting B** rồi tìm lại cùng từ khóa thì có đủ 2 kết quả.\n\n[Khi gộp kết quả](https://github.com/ctdoteam1110/ctdozlite/blob/a3bb5ea3"
    },
    {
      "number": 395,
      "title": "bug: Nút “Đã lưu” trong thông tin hội thoại đọc được dữ liệu nhưng không mở danh sách",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:21:44Z",
      "closedAt": "2026-12-26T17:23:25Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Bấm **Đã lưu** không hiện danh sách tin đã lưu. Nút **Đánh dấu** bên cạnh chỉ lọc tin của hội thoại hiện tại, nên không thể dùng nó để xem lại tin đã lưu ở nhiều chat.\n\n### Tái hiện\n1. Nhấp phải một tin văn bản và chọn **Lưu tin nhắn**. Đợi lưu xong.\n2. Mở bảng thông tin hội thoại bên phải. Bấm **★ Đã lưu** (gợi ý: “Xem danh sách tin đã lưu”).\n3. Kiểm tra xem cửa sổ **Đã lưu** có xuất hiện không.\n\n**Thực tế:** kiểm thử với một bản ghi đã lưu cho thấy số mục trong bộ nhớ tăng từ 0 lên 1, nội dung đúng, nhưng `saved_modal_open` vẫn là `false`. [Đoạn xử lý nút](https://github.com/ctdoteam1110/ctd"
    },
    {
      "number": 394,
      "title": "bug: “Để sau” làm mất toàn bộ lời nhắc đến hạn; “Xem ngay” cũng mất mục khi chưa tải được tin",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:18:32Z",
      "closedAt": "2026-12-26T19:25:17Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Khi hai việc đến hạn cùng lúc, bấm **Để sau** khiến cả hai biến mất khỏi banner lẫn danh sách nhắc. Không có mốc mới để ứng dụng nhắc lại.\n\n### Cách tái hiện\n1. Ở hai hội thoại khác nhau, nhấp phải một tin → **Nhắc tôi về tin này**. Đặt cả hai vào cùng một phút.\n2. Khi hiện **Xem ngay (2 nhắc)**, bấm **Để sau**. Mở lại **Danh sách nhắc** và kiểm tra các mục vừa hoãn.\n3. Thử lại với một tin cũ vẫn còn trong lịch sử nhưng chưa tải vào cửa sổ chat. Bấm **Xem ngay** khi lời nhắc đó đứng đầu.\n\n### Kết quả kiểm thử\n| Thao tác với 2 lời nhắc | Kết quả |\n|---|---|\n| Để sau | 0 mục trên banner, 0 mục t"
    },
    {
      "number": 393,
      "title": "bug: Chọn “Mai 8h” từ 08:00 lại nhắc vào ngày kia, “Tối nay 18:00” có thể hẹn gửi sang hôm sau",
      "state": "CLOSED",
      "createdAt": "2026-12-26T04:17:44Z",
      "closedAt": "2026-12-27T18:08:39Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Lúc 10:30 ngày 15/01, chọn **Nhắc tôi về tin này → Mai 8h** thì cả ngày ghi sau nhãn lẫn lịch đã lưu đều là **08:00 ngày 17/01**. Người dùng trông chờ ngày 16/01 có thể lỡ việc một ngày.\n\n### Cách tái hiện\n1. Nhấp phải một tin nhắn, chọn **Nhắc tôi về tin này** rồi xem ngày bên cạnh các mốc nhanh. Chọn một mốc và kiểm tra **Danh sách nhắc**.\n2. Để đối chiếu với hẹn gửi, nhập nội dung vào ô soạn, mở đồng hồ **Hẹn giờ gửi tin nhắn & Nhắc hẹn** rồi chọn **Tối nay 18:00**. Kiểm tra lịch vừa tạo.\n\n| Giờ thao tác ngày 15/01/2027 | Nút | Lịch thực tế |\n|---|---|---|\n| 07:59 | Nhắc: Mai 8h | 16/01 08:"
    },
    {
      "number": 389,
      "title": "bug: Ứng dụng báo “Đã sửa tin nhắn” dù thu hồi tin cũ thất bại",
      "state": "CLOSED",
      "createdAt": "2026-12-25T17:51:23Z",
      "closedAt": "2026-12-27T17:27:25Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Ví dụ đổi giờ hẹn từ 9 giờ sang 10 giờ: người gửi thấy tin cũ đã được thay bằng tin mới, trong khi phía nhận có thể vẫn còn **cả hai giờ hẹn**.\n\n## Cách tái hiện bằng bộ gửi giả\n1. Chuẩn bị một tin văn bản đã có ID máy chủ, nội dung “9 AM”. Chọn **Sửa** và đổi thành “10 AM”.\n2. Cho thao tác thu hồi trả lỗi, nhưng nếu có lệnh gửi tin mới thì cho trả thành công với ID mới.\n3. Kiểm tra thứ tự lệnh, nội dung bong bóng phía gửi và trạng thái của GUI.\n\n## Kết quả kiểm thử\n| Thu hồi | Gửi mới | Kết quả phía gửi |\n|---|---|---|\n| Thất bại | Thành công | Vẫn gọi gửi mới, thay tin cũ bằng “10 AM”, gắn c"
    },
    {
      "number": 388,
      "title": "bug: Tin hẹn giờ gửi lỗi vẫn hiện “Tiếp theo”; bấm “Gửi ngay” khi mất mạng có thể mất luôn mục để thử lại",
      "state": "CLOSED",
      "createdAt": "2026-12-25T17:49:56Z",
      "closedAt": "2026-12-27T18:08:38Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Cùng một lỗi mất mạng nhưng hai cách gửi lịch cho kết quả khác nhau. Người dùng khó biết tin nào đã thất bại và có thể mất nội dung cần gửi lại.\n\n## Ca 1 — Chờ đến giờ tự gửi\n1. Đặt hai tin cho cùng một chat: “A meeting” sau 30 giây và “Another meeting” sau 50 phút.\n2. Cho lần gửi đầu tiên trả lỗi mất mạng rồi xem thanh hẹn giờ và hộp **Quản lý**.\n\n**Đã kiểm tra:** SQLite lưu tin đầu là `failed` với lý do `offline`, tin sau vẫn `pending`. Toàn bộ chữ trên hai phần giao diện vẫn như trước khi gửi. Thanh báo **Hẹn giờ gửi (2) · Tiếp theo lúc … “A meeting”** trỏ tới tin lỗi đã quá giờ. Không có t"
    },
    {
      "number": 387,
      "title": "bug: Tin nhắn gửi thất bại ở chat A lại được lưu thành bản nháp của chat B",
      "state": "CLOSED",
      "createdAt": "2026-12-25T17:49:20Z",
      "closedAt": "2026-12-26T17:09:46Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Nếu chuyển cuộc trò chuyện trong lúc chờ kết quả gửi tin, lỗi trả về muộn có thể đưa nguyên văn tin của A vào ô nhập B. Quay lại A thì không thấy nội dung cần gửi lại. Lỗi xảy ra với **tin văn bản thường**, không cần ảnh hay ghi âm và không tự gửi tin cho B.\n\n## Cách tái hiện\n1. Từ chat Alice, gửi “Only for Alice”. Giữ kết quả gửi ở worker giả để mô phỏng mạng chậm.\n2. Chuyển sang chat Bob đang có ô nhập trống, sau đó cho lệnh gửi tới Alice trả lỗi mất mạng.\n3. Kiểm tra ô nhập của Bob, chuyển về Alice và xem bản nháp theo từng hội thoại.\n\n## Kết quả kiểm thử\n- Sự kiện lỗi vẫn mang đúng `thread"
    },
    {
      "number": 386,
      "title": "bug: Sửa lịch gửi của Alice từ chat Bob hiện sai người nhận và ghi đè bản nháp của Bob",
      "state": "CLOSED",
      "createdAt": "2026-12-25T17:48:50Z",
      "closedAt": "2026-12-27T17:39:05Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Trong hộp hẹn giờ, dòng **Người nhận** có thể ghi Bob trong khi nội dung vừa sửa sẽ được gửi cho Alice. Nếu bấm Esc thay vì lưu, nội dung của lịch Alice lại nằm trong ô soạn của Bob.\n\n## Cách tái hiện\n1. Tạo một lịch gửi “Day one” cho Alice sau 1 giờ.\n2. Mở chat Bob → bấm đồng hồ → trong danh sách phía dưới, chọn **Sửa** ở dòng của Alice.\n3. Đối chiếu dòng **Người nhận** phía trên với tên trên dòng lịch. Đổi nội dung thành “Day two” → **Cập nhật lịch**.\n4. Kiểm tra đích gửi khi lịch đến hạn bằng bộ gửi giả. Ở ca riêng, nhập nháp “Draft for Bob” trước bước 2, bấm **Sửa** rồi nhấn **Esc**.\n\n## K"
    },
    {
      "number": 385,
      "title": "bug: Bấm lưu khi chưa thay đổi nội dung trong chế độ Sửa lại gửi thêm một tin giống hệt",
      "state": "CLOSED",
      "createdAt": "2026-12-25T17:09:13Z",
      "closedAt": "2026-12-26T16:40:51Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Thanh **Đang sửa tin nhắn** hướng dẫn “Enter để lưu”. Nếu người dùng mở ra xem rồi bấm Enter mà không thay đổi nội dung, ứng dụng lại yêu cầu gửi một tin mới. Tin gốc vẫn còn, nên người nhận có thể nhận cùng nội dung hai lần.\n\n## Cách kiểm tra\n1. Trong hội thoại thử nghiệm, gửi tin văn bản thường “Hẹn lúc 9 giờ” (không trích dẫn, không đính kèm).\n2. Trong vòng 15 phút, nhấp chuột phải vào tin vừa gửi → **Sửa**.\n3. Giữ nguyên nội dung rồi bấm **Gửi**, hoặc nhấn Enter nếu đang dùng Enter để gửi. Thử lại với trường hợp sửa vài chữ rồi hoàn tác về nguyên văn trước khi lưu.\n\n**Theo mã hiện tại:** K"
    },
    {
      "number": 384,
      "title": "bug: Đổi hội thoại khi đang soạn có thể gửi nhầm ảnh hoặc tin nhắn thoại sang chat mới",
      "state": "CLOSED",
      "createdAt": "2026-12-25T17:07:23Z",
      "closedAt": "2026-12-28T16:09:28Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Khi đang soạn ở A rồi chuyển sang B để trả lời nhanh, phần chữ đổi theo hội thoại nhưng ảnh chờ gửi và bản ghi âm vẫn dùng chung. Người dùng có thể gửi cả ảnh của A dù chỉ muốn trả lời B bằng chữ. **Đổi chat không tự gửi gì**; vấn đề xảy ra ở lần bấm Gửi tiếp theo.\n\n## Cách kiểm tra\nDùng hai hội thoại thử nghiệm A và B. Có thể kiểm tra lệnh gửi bằng worker giả, không cần gửi tin thật.\n\n1. Ở A, dán một ảnh mẫu bằng Ctrl+V. Đợi ảnh hiện trên thanh đính kèm, chưa gửi.\n2. Chọn B ở danh sách bên trái. Kiểm tra xem ảnh của A còn trên thanh đính kèm không.\n3. Gõ “Đã nhận” ở B và bấm **Gửi**. Theo mã "
    },
    {
      "number": 382,
      "title": "bug: Lỗi hiển thị emoji",
      "state": "CLOSED",
      "createdAt": "2026-12-25T15:21:34Z",
      "closedAt": "2026-12-25T17:06:31Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Hero-Entertainment114",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 25H2\n- **Phiên bản `ctdozlite`:** v0.2.0\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. Mở ctdozlite\n2. Gửi hoặc nhập 1 chuỗi emoji liên tiếp\n3. Lỗi hiển thị sẽ xuất hiện\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Các emoji nằm đè lê"
    },
    {
      "number": 381,
      "title": "bug:  lỗi giao diện win11 khi  đóng app xuống tray",
      "state": "CLOSED",
      "createdAt": "2026-12-25T11:35:03Z",
      "closedAt": "2026-12-25T17:06:31Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "therielwen",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 380,
      "title": "bug: hiện khung cửa sổ trống ở góc màn hình khi ẩn xuống system tray",
      "state": "CLOSED",
      "createdAt": "2026-12-25T11:27:49Z",
      "closedAt": "2026-12-25T17:06:30Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "dueule452-oss",
        "name": "",
        "is_bot": false
      },
      "body": "- Môi trường: Windows 11 26H2 (build 26300.10251), ctdozlite 0.2.0, chế độ chạy: GUI\n- khi ẩn ctdozlite xuống tray thì trên desktop còn 1 khung cửa sổ trong suốt, mở lại thì mất, ẩn xuống taskbar k có\n\n<img width=\"1920\" height=\"858\" alt=\"{B685952D-3FB4-4D27-AB6F-69E1C287F625}\" src=\"https://github.com/user-attachments/assets/2a53fd6f-9ad6-40ee-a8c6-7ae003600f0f\" />"
    },
    {
      "number": 379,
      "title": "bug: ctdozlite sử dụng nhiều CPU và GPU",
      "state": "CLOSED",
      "createdAt": "2026-12-25T10:54:56Z",
      "closedAt": "2026-12-25T17:06:30Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "dueule452-oss",
        "name": "",
        "is_bot": false
      },
      "body": "Môi trường: Windows 11 26H2 (build 26300.10251), ctdozlite 0.2.0, chế độ chạy: GUI\n\nCấu hình: Intel Core i5-1035G1, Intel UHD Graphics\n\nTình trạng:\n- Mở app để im không thao tác nhưng CPU/GPU vẫn cao liên tục, khi ẩn xuống taskbar/tray thì hết, mở lên thì bị lại (mình đoán do phần vẽ giao diện).\n- App rất lag/giật khi mới mở (cuộn tin nhắn, chuyển cuộc trò chuyện hay gõ chữ đều bị trễ/khựng), sau 1 thời gian thì bớt lag nhưng vẫn ăn nhiều CPU và GPU.\n\nctdozlite:\n- Đang mở\n<img width=\"1920\" height=\"1080\" alt=\"{0C4462C6-E980-49BD-99D4-E53218BBE271}\" src=\"https://github.com/user-attachments/asset"
    },
    {
      "number": 377,
      "title": "bug: v0.2.0 không tải/xem trước được file đính kèm — allowlist thiếu dlfl.vn (và dlmd.me cho video)",
      "state": "CLOSED",
      "createdAt": "2026-12-25T10:22:56Z",
      "closedAt": "2026-12-25T16:30:04Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "firzen35",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\nMôi trường: Windows, ctdozlite v0.2.0, GUI.\n\n## Các bước tái hiện\nNhận file .xlsx qua chat 1-1 rồi bấm tải/xem trước.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** bấm tải báo “Lỗi lưu tập tin: Từ chối tải tập tin từ URL ngoài hệ thống Zalo.”, xem trước cũng báo “Từ chối xem trước URL ngoài hệ thống Zalo.”\n\nKiểm tra dữ liệu lịch sử tại máy: URL tải file là https://file-stal-4.dlfl.vn/... (https, cổng mặc định, không userinfo). Luật trong src/endpoints.rs chỉ cho qua zalo.me, zdn.vn, zadn.vn, zaloapp.com nên URL này bị chặn trước khi gọi mạng. Trong lịch sử còn gặp nhiều host fil"
    },
    {
      "number": 370,
      "title": "fix(ui): icon khay hệ thống Windows không hiện huy hiệu tin chưa đọc",
      "state": "CLOSED",
      "createdAt": "2026-12-24T21:36:22Z",
      "closedAt": "2026-12-25T17:14:45Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nTrên Windows, khi đóng cửa sổ xuống khay hệ thống (*Close-to-Tray*), icon ở khay luôn là logo tĩnh. Có tin nhắn mới thì chỉ có thông báo hiện lên rồi biến mất, sau đó không còn dấu hiệu nào cho biết đang có tin chưa đọc.\n\n**Kỳ vọng:** icon ở khay hiện huy hiệu đỏ kèm số tin chưa đọc, giống huy hiệu trên icon Taskbar (#354). Đọc hết thì trở về icon thường.\n\n## Reproduction\n\n1. Bật \"Thu xuống khay khi đóng\" rồi đóng cửa sổ để app nằm ở khay.\n2. Nhận một tin nhắn mới.\n3. Nhìn icon `ctdozlite` ở khay: không có huy hiệu, tooltip vẫn chỉ là `ctdozlite`.\n\n## Area\n\nui\n\n## Nguyên nhân\n\n- `u"
    },
    {
      "number": 366,
      "title": "bug: Cửa sổ gọi xuất hiện khi gọi ở app Zalo gốc trên điện thoại",
      "state": "CLOSED",
      "createdAt": "2026-12-24T09:16:22Z",
      "closedAt": "2026-12-24T15:49:43Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 26H2\n- **Phiên bản `ctdozlite`:** v0.2.0 (Chính thức)\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\nSử dụng App Zalo gốc trên điện thoại gọi cho 1 người bất kì. ( Với Zalo PC gốc mình chưa thử )\n\n## Kết quả thực tế vs. kỳ vọng\n- "
    },
    {
      "number": 363,
      "title": "fix(gui): Từ chối xem trước/tải file khi link_url nằm ngoài allowlist host Zalo",
      "state": "CLOSED",
      "createdAt": "2026-12-24T07:24:42Z",
      "closedAt": "2026-12-24T09:50:33Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nBấm **Xem trước** trên bubble file đính kèm (PDF/Office/text...) thì app báo:\n\n> `Từ chối xem trước URL ngoài hệ thống Zalo.`\n\nvà không xem trước được, dù bubble file vẫn hiển thị bình thường. Đây không phải lỗi mạng hay lỗi đọc nội dung file: app chặn ngay trước khi tải, vì `link_url` của tin nhắn không qua được allowlist host Zalo. Hai thao tác anh em dùng cùng allowlist này cũng sẽ bị chặn tương tự với cùng URL:\n\n- `Từ chối tải tập tin từ URL ngoài hệ thống Zalo.` (nút Tải xuống)\n- `Từ chối tải media từ URL ngoài hệ thống Zalo.`\n\n**Hành vi kỳ vọng:** file đính kèm do Zalo CDN ph"
    },
    {
      "number": 361,
      "title": "feat(gui): chụp màn hình toàn cục Ctrl+Alt+S với overlay vẽ chú thích và đưa ảnh vào composer",
      "state": "CLOSED",
      "createdAt": "2026-12-24T02:18:00Z",
      "closedAt": "2026-12-25T18:08:19Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nHiện tại `ctdozlite` chỉ có chụp màn hình cơ bản bằng cách gọi công cụ hệ điều hành (`ms-screenclip:` trên Windows, `screencapture` trên macOS, `flameshot`/công cụ khác trên Linux), phím tắt chỉ hoạt động khi ứng dụng đang focus và không có trình sửa ảnh kèm theo. Người dùng muốn có trải nghiệm giống Zalo PC: nhấn `Ctrl+Alt+S` ở bất kỳ cửa sổ nào, chọn vùng màn hình, vẽ khung chú thích/chèn chữ rồi copy ảnh hoặc đưa thẳng ảnh vào ô soạn tin nhắn của hội thoại đang mở.\n\n### Proposal\n\n- Đăng ký phím tắt toàn cục `Ctrl+Alt+S` (Alt+Ctrl+S) trên Windows; hoạt động cả khi `ctdozlite` đa"
    },
    {
      "number": 360,
      "title": "bug: Tag tên (@mention) gửi đi thành text thuần, Zalo PC không nhận diện",
      "state": "CLOSED",
      "createdAt": "2026-12-24T01:59:01Z",
      "closedAt": "2026-12-24T02:17:17Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11\n- **Phiên bản `ctdozlite`:** v0.1.9-beta.2\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở `ctdozlite` ở chế độ GUI và vào một cuộc trò chuyện nhóm.\n2. Gõ `@`, chọn một thành viên từ danh sách gợi ý (ví dụ `@Nguyễn Anh Vũ`) rồi gửi tin nhắn.\n3. Quan sát tin nhắn vừa gửi trong `ctdozlite`: tên được tô sáng và bấm vào được.\n4. Mở cùng cuộc trò chuyện trên Zalo PC: nội dung chỉ hiển thị dạng text thuần `@Nguyễn Anh Vũ`, không phải tag mention.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Trong `ctdozlite`, `@Nguyễn Anh Vũ` trông như đã đ"
    },
    {
      "number": 355,
      "title": "bug: Cuộc gọi đã nghe trên điện thoại bị ghi thành \"Cuộc gọi nhỡ\" (hiện hai thẻ)",
      "state": "CLOSED",
      "createdAt": "2026-12-23T07:57:57Z",
      "closedAt": "2026-12-23T16:12:21Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "## Hiện tượng\n\nCó cuộc gọi thoại đến, ứng dụng trên máy tính đổ chuông, tôi nhấc máy trên điện thoại và cuộc gọi kết nối bình thường. Sau đó khung chat trên ctdozlite hiện **hai** thẻ, cả hai đều ghi \"Cuộc gọi nhỡ\":\n\n- Thẻ bên phải: \"Cuộc gọi nhỡ · Thoại · 11:43:44\"\n- Thẻ bên trái: \"Cuộc gọi nhỡ · Thoại · 11:43\"\n\n## Mong đợi\n\nMột thẻ duy nhất, ghi \"Cuộc gọi thoại đến\" kèm thời lượng, giống ứng dụng Zalo chính thức.\n\n## Cách tái hiện\n\n1. Đăng nhập cùng tài khoản trên điện thoại và ctdozlite.\n2. Nhờ người khác gọi thoại đến.\n3. Nhấc máy trên điện thoại, nói vài giây rồi cúp.\n4. Xem khung chat tr"
    },
    {
      "number": 354,
      "title": "feat(<scope>): <summary>Thêm tính năng hiện số tin nhắn chưa đọc ở icon dưới thanh taskbar",
      "state": "CLOSED",
      "createdAt": "2026-12-23T06:45:55Z",
      "closedAt": "2026-12-23T13:42:47Z",
      "labels": [],
      "author": {
        "login": "Ferael1223",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nBổ sung badge hiển thị số lượng tin nhắn chưa đọc màu đỏ trên biểu tượng ứng dụng tại thanh taskbar, tương tự Zalo bản gốc. Tính năng này giúp người dùng nhận biết kịp thời khi có tin nhắn mới trong lúc thu nhỏ cửa sổ hoặc rời khỏi máy tính, hạn chế tình trạng sót tin.\n\n### Proposal\n\nVấn đề: Khi ứng dụng không mở cửa sổ hoặc người dùng quay lại sau lúc rời máy, khó nhận biết có tin nhắn đến.\nGiải pháp: Hiển thị số tin nhắn chưa đọc (màu đỏ) ngay trên icon ứng dụng ở taskbar, giống trải nghiệm của Zalo gốc.\nMục tiêu: Tránh miss tin nhắn quan trọng.\n\n### Evidence\n\n- Evidence / captu"
    },
    {
      "number": 353,
      "title": "bug: Sau khi bấm \"Xóa chỉ ở phía tôi\", khi tôi quay lại thì ô trống xuất hiện.",
      "state": "CLOSED",
      "createdAt": "2026-12-23T01:21:17Z",
      "closedAt": "2026-12-23T16:12:20Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "randomfossfan",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 26H2\n- **Phiên bản `ctdozlite`:** v0.1.9\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở `ctdozlite` ở chế độ GUI (`ctdozlite --gui`) và vào một cuộc trò chuyện.\n2. Nhập tin nhắn vào cuộc trò chuyện.\n3. Sau đó tôi đã chọn `Xóa chỉ ở phía tôi`.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Sau khi chọn `Xóa chỉ ở phía tôi`, 1 ô trống đã hiện ra khi tôi quay lại cuộc trò chuyện đó, và khi bấm `Xóa chỉ ở phía tôi` nhiều lần, nhiều ô trống xuất hiện.\n\n<img width=\"467\" height=\"367\" alt=\"image\" src=\"https://github.com/user-attachments/assets"
    },
    {
      "number": 350,
      "title": "bug: Chữ bị trùng màu với nền khung nhập văn bản",
      "state": "CLOSED",
      "createdAt": "2026-12-22T14:29:12Z",
      "closedAt": "2026-12-22T18:07:09Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "ahgm0",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 26H2\n- **Phiên bản `ctdozlite`:** v0.2.0-beta\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở `ctdozlite` ở chế độ GUI (`ctdozlite --gui`) và vào một cuộc trò chuyện.\n2. Nhấn vào ô nhập tin nhắn ở phía dưới màn hình.\n3. Gõ nội dung tin nhắn (không phải khoảng trắng) và quan sát vùng nhập liệu trong vài giây đầu.\n4. Chờ thêm vài giây để xem trạng thái hiển thị của văn bản vừa gõ.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Trong vài giây đầu sau khi gõ, chữ bị ẩn/tiệp màu với nền ô nhập (nhìn như trống dù con trỏ vẫn đang ở đó, như ản"
    },
    {
      "number": 327,
      "title": "feat(<scope>): Mở rộng custom theme",
      "state": "CLOSED",
      "createdAt": "2026-12-21T07:21:24Z",
      "closedAt": "2026-12-22T17:17:31Z",
      "labels": [],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nMở rộng custom theme hơn\n\n### Proposal\n\n<img width=\"896\" height=\"683\" alt=\"image\" src=\"https://github.com/user-attachments/assets/e719761b-a793-45e3-8147-d57377cd88e1\" />\n\nNhin chỉ chỉnh đc mấy màu nhấn ở mấy nút hơi chán, nếu mở rộng ra giao diện, màu text,... thì nó sẽ đẹp hơn, mình đề xuất thêm những tuỳ chỉnh nâng cao sâu giao diện hơn, bổ sung thêm màu mặc định dev thêm vào mấy nút  màu nhấn.\n\n### Evidence\n\nKo ghi\n\n\n### Context\n\nKo ghi\n"
    },
    {
      "number": 326,
      "title": "bug: Lỗi UI setting",
      "state": "CLOSED",
      "createdAt": "2026-12-21T07:15:58Z",
      "closedAt": "2026-12-22T18:08:19Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 26H2 26300.10253\n- **Phiên bản `ctdozlite`:** v0.1.9 (Chính thức)\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\nVào setting app\n\n## Kết quả thực tế\nMột số lỗi giao diện\n- Lỗi bo góc cửa sổ setting\n\n<img width=\"879\" height=\"644\" a"
    },
    {
      "number": 315,
      "title": "bug: lỗi không xem thông tin tài khoàn được",
      "state": "CLOSED",
      "createdAt": "2026-12-17T18:34:26Z",
      "closedAt": "2026-12-23T15:12:55Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "11kio",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 314,
      "title": "bug: bao lỗi thiếu opengl khi chạy bản portable trên windows 10",
      "state": "CLOSED",
      "createdAt": "2026-12-17T06:05:08Z",
      "closedAt": "2026-12-18T11:45:45Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "atoneusmax",
        "name": "",
        "is_bot": false
      },
      "body": "[crash.log](https://github.com/user-attachments/files/36482405/crash.log)\n\n> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Ch"
    },
    {
      "number": 310,
      "title": "bug: Không thể thu gọn / ẩn xuống khay hệ thống (Minimize / Close to Tray) trên Linux Wayland",
      "state": "CLOSED",
      "createdAt": "2026-12-16T04:38:12Z",
      "closedAt": "2026-12-22T18:09:55Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "tunkyothedev",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Fedora Linux 45 (Workstation Edition), Hyprland 0.57.2 (Wayland) + Waybar (có hỗ trợ khay `StatusNotifierItem` / `ksni`)\n- **Phiên bản `ctdozlite`:** `v0.1.8` (AppImage `x86_64`)\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Chạy `ctdozlite v0.1.8` ở chế độ Wayland mặc định (`--gui`).\n2. Quan sát trên khay hệ thống của Waybar thấy biểu tượng `ctdozlite` (`ksni`) đã xuất hiện bình thường.\n3. Bấm nút **`X`** hoặc nút **`-`** (Thu nhỏ) trên thanh tiêu đề với mong muốn ẩn app xuống khay để chạy ngầm.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:**\n  - K"
    },
    {
      "number": 309,
      "title": "bug: Tin nhắn và thẻ OA trong đoạn chat Hệ thống (Zalo OA, Trợ lý Kiki) bị lệch và cắt nửa bên trái",
      "state": "CLOSED",
      "createdAt": "2026-12-16T04:34:56Z",
      "closedAt": "2026-12-18T11:45:41Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "tunkyothedev",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Fedora Linux 45 (Workstation Edition), Hyprland 0.57.2 (chạy AppImage qua XWayland với `env -u WAYLAND_DISPLAY WINIT_X11_SCALE_FACTOR=1`)\n- **Phiên bản `ctdozlite`:** `v0.1.8` (AppImage `x86_64`)\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở `ctdozlite v0.1.8` ở chế độ GUI.\n2. Bấm vào một cuộc trò chuyện Hệ thống / Official Account có chứa thẻ OA (ví dụ **Zalo** hoặc **Trợ lý Kiki**).\n3. Quan sát khu vực hiển thị nội dung tin nhắn ở khung giữa.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Toàn bộ các bong bóng tin nhắn và thẻ OA bên trái trong"
    },
    {
      "number": 306,
      "title": "feat: Hỗ trợ copy dữ liệu hình ảnh (bitmap/PNG) ra clipboard từ tin nhắn và ImageViewer",
      "state": "CLOSED",
      "createdAt": "2026-12-15T12:07:47Z",
      "closedAt": "2026-12-18T11:45:32Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "thanhlouis",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 10 LTSC (21H2)\n- **Phiên bản `ctdozlite`:** v0.1.8\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Hành vi hiện tại\nHiện tại không có cách nào copy trực tiếp dữ liệu hình ảnh từ app để dán (`Ctrl+V`) sang trình duyệt hoặc ứng dụng khác:\n1. **Chuột phải vào tin nhắn ảnh → Sao chép tin nhắn:** Chỉ copy chuỗi text `[Hình ảnh]`.\n2. **Mở xem ảnh → bấm `Ctrl+C`:** Không có tác dụng (không copy gì vào clipboard).\n3. **Mở xem ảnh → bấm nút Sao chép:** Chỉ copy đường dẫn URL ảnh (dạng `https://photo-stal-...zdn.vn/...jpg`).\n\n## Kỳ vọng / Đề xuất\n- Bổ sung tùy chọn **Sao c"
    },
    {
      "number": 305,
      "title": "feat(Dữ liệu):",
      "state": "CLOSED",
      "createdAt": "2026-12-15T09:32:58Z",
      "closedAt": "2026-12-16T10:52:25Z",
      "labels": [],
      "author": {
        "login": "halbminh",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nCần thêm chức năng import lại dữ liệu từ zalo cũ\n\n### Proposal\n\nMình không cái này viết sao\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 304,
      "title": "[Windows] Đọc tin ở Zalo chính thức rồi ctdozlite vẫn hiện chưa đọc, không đồng bộ trạng thái đã đọc theo thời gian thực",
      "state": "CLOSED",
      "createdAt": "2026-12-15T09:31:30Z",
      "closedAt": "2026-12-16T11:31:43Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "firzen35",
        "name": "",
        "is_bot": false
      },
      "body": "Chào tác giả, mình đang dùng ctdozlite v0.1.7 trên Windows 10, chạy song song với Zalo PC chính thức cùng một tài khoản.\n\nHiện tượng:\n1. Có tin nhắn mới, cả Zalo chính thức và ctdozlite đều hiện chưa đọc.\n2. Mình mở hội thoại đọc trong Zalo chính thức, bên đó hết chưa đọc.\n3. ctdozlite vẫn giữ nguyên huy hiệu chưa đọc, không tự cập nhật dù để lâu. Chỉ khi khởi động lại ctdozlite hoặc bấm đồng bộ thì huy hiệu mới mất.\n4. Chiều ngược lại cũng vậy: đọc trong ctdozlite thì Zalo chính thức vẫn hiện chưa đọc.\n\nMình có xem qua mã nguồn v0.1.7 thì thấy trạng thái chưa đọc theo con trỏ đã đọc phía máy "
    },
    {
      "number": 303,
      "title": "bug: UI bị nháy màu",
      "state": "CLOSED",
      "createdAt": "2026-12-15T08:16:07Z",
      "closedAt": "2026-12-16T11:31:40Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "CDinhh",
        "name": "",
        "is_bot": false
      },
      "body": "https://github.com/user-attachments/assets/81eec01f-2bf0-4813-814f-19470207d5fd\n\n## Môi trường\n- **Hệ điều hành:** Window 11 26h2\n- **Phiên bản `ctdozlite`:** v0.1.8\n\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** màn hình bị nháy liên tục không rõ lý do (cả full screen cả windowed). lỗi font be vietnam pro, đổi sang font khác thì ok\n- **Kỳ vọng:** không bị nháy màn hình, khá khó chịu\n\n"
    },
    {
      "number": 302,
      "title": "bug: Thông báo người gọi bặt/tắt MIC đang bị ngược",
      "state": "CLOSED",
      "createdAt": "2026-12-15T05:41:01Z",
      "closedAt": "2026-12-16T11:31:37Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "toolbykien",
        "name": "",
        "is_bot": false
      },
      "body": "Cái gửi thông tin người gọi bật hay tắt mic đang bị ngược á b.\nĐang bật mic nói chuyện bình thường thì bên kia lại hiện thông báo người gọi đang tắt mic, còn thực sự tắt mic thì bên kia lại mất cái thông báo đó.\ncái này b ktra thử xem không biết do máy mình hay do phần mềm nữa."
    },
    {
      "number": 301,
      "title": "[Windows] Thu xuống khay hệ thống thì thông báo mất tên người gửi và nội dung, dù đang để bong bóng đầy đủ",
      "state": "CLOSED",
      "createdAt": "2026-12-15T01:01:59Z",
      "closedAt": "2026-12-16T11:31:34Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "firzen35",
        "name": "",
        "is_bot": false
      },
      "body": "Chào tác giả, mình đang dùng ctdozlite v0.1.7 trên Windows 10, chế độ GUI.\nCài đặt thông báo đang để mặc định: bật thông báo, bong bóng ở khay hệ thống\nlà \"Bong bóng chat đầy đủ\", đóng cửa sổ thì thu xuống khay hệ thống.\n\nHiện tượng:\n1. Bấm nút thu nhỏ (-) để cửa sổ xuống taskbar, có tin nhắn mới thì hiện\n   thẻ thông báo góc màn hình đầy đủ avatar, tên người gửi, nội dung tin\n   và ô trả lời nhanh. Phần này rất tốt.\n2. Bấm nút X để app thu xuống khay hệ thống (system tray), có tin nhắn mới\n   thì chỉ hiện thông báo Windows với nội dung cố định \"Bạn có tin nhắn mới\",\n   không có tên người gửi "
    },
    {
      "number": 291,
      "title": "bug(ui): tin nhắn nhiều dòng bị gộp thành một dòng trong bong bóng chat",
      "state": "CLOSED",
      "createdAt": "2026-12-14T04:00:33Z",
      "closedAt": "2026-12-15T02:52:56Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Kết quả mong muốn\nTin nhắn văn bản có xuống dòng (copy/paste hoặc Shift+Enter) hiển thị đúng từng dòng, kể cả dòng trống giữa các đoạn, trong bong bóng chat.\n\n## Tái hiện\n1. Copy một đoạn văn bản nhiều dòng (vd. `Dòng 1` / `Dòng 2` / *(dòng trống)* / `Đoạn mới`).\n2. Dán vào ô soạn tin và gửi (hoặc nhận một tin nhiều dòng từ Zalo điện thoại/web).\n3. **Thực tế:** bong bóng hiển thị `Dòng 1 Dòng 2 Đoạn mới` trên một dòng.\n4. **Mong muốn:** giữ nguyên xuống dòng và dòng trống như nội dung gốc.\n\n## Nguyên nhân gốc\n- `sanitize_message_markers` (`src/gui/messages.rs`) chạy trên đường render tin vă"
    },
    {
      "number": 288,
      "title": "feat(notification): sử dụng thông báo native của Windows 11 thay cho thông báo built-in",
      "state": "CLOSED",
      "createdAt": "2026-12-13T13:06:39Z",
      "closedAt": "2026-12-23T14:33:36Z",
      "labels": [],
      "author": {
        "login": "khonloi",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nHiện tại, `ctdozlite` đang sử dụng hệ thống thông báo tự dựng (built-in notification) bên trong ứng dụng. Tuy nhiên, cơ chế này gặp một số hạn chế về trải nghiệm người dùng trên Windows 11 như:\n- Không tích hợp với **Notification Center** (Action Center) để xem lại tin nhắn.\n- Không tuân theo các thiết lập hệ thống như chế độ **Do Not Disturb** (Không làm phiền) hoặc **Focus Assist** khi người dùng đang chia sẻ màn hình/làm việc.\n- Pop-up hiện ra sẽ block một phần màn hình ứng dụng khác\n\nMình đề xuất chuyển sang sử dụng Native Windows Toast Notifications để giúp ứng dụng hoạt động"
    },
    {
      "number": 287,
      "title": "fix(chat): đồng bộ từ điện thoại tạo nhóm trùng (<gid> và g<gid>)",
      "state": "CLOSED",
      "createdAt": "2026-12-13T09:01:09Z",
      "closedAt": "2026-12-14T17:36:42Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Outcome\nSau \"Đồng bộ tin nhắn từ điện thoại\", mỗi nhóm chỉ hiện **1** dòng trong danh sách hội thoại, lịch sử tin nhắn của nhóm nằm chung một thread.\n\n## Hiện tượng\nSau khi sync, danh sách hội thoại có 2 dòng cho cùng một nhóm (cùng tên, thường cùng avatar, cùng preview). Một bản có avatar nhóm, bản còn lại không có avatar (hiện chữ cái đầu tên). Ảnh chụp màn hình (đã che tên) sẽ bổ sung trong comment.\n\n## Evidence (DB local, profile `acc2`, đọc read-only, 13/12/2026)\n`<uin>_history.db`, bảng `threads`:\n- 264 thread, 74 có `is_group=1` → **38 id dạng `<gid>` + 36 id dạng `g<gid>`**.\n- **36/"
    },
    {
      "number": 286,
      "title": "feat(<scope>): <summary>thêm icon zalo vào app",
      "state": "CLOSED",
      "createdAt": "2026-12-13T06:52:43Z",
      "closedAt": "2026-12-14T13:42:05Z",
      "labels": [],
      "author": {
        "login": "momovu69",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nthêm icon zalo vào app\n\n### Proposal\n\nthêm icon zalo vào app\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 285,
      "title": "feat(<scope>): <summary>Nghe tin nhắn thoại từ client",
      "state": "CLOSED",
      "createdAt": "2026-12-13T01:17:18Z",
      "closedAt": "2026-12-16T11:31:31Z",
      "labels": [],
      "author": {
        "login": "momovu69",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nCần nghe tin nhắn thoại từ client không phải bật web\n\n### Proposal\n\nCần nghe tin nhắn thoại từ client không phải bật web\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 281,
      "title": "fix(<scope>): <summary> lỗi đăng nhập",
      "state": "CLOSED",
      "createdAt": "2026-12-11T09:06:53Z",
      "closedAt": "2026-12-12T11:54:42Z",
      "labels": [],
      "author": {
        "login": "nthuc",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n⚠️ error sending request for url (https://wpa.zaloapp.com/api/login/reqqr?client_time=)\n\n### Reproduction\n\n1.\n2.\n3.\n\n\n### Area\n\nauth\n\n### Server error_code (if any)\n\n_No response_\n\n### Environment\n\n- OS / Version:\n- ctdozlite version:\n- Interface: GUI / TUI\n- Logs (redacted):\n\n\n### Secret check\n\n- [x] I confirm no session tokens, cookies, IMEI, phone numbers or raw captures are included."
    },
    {
      "number": 279,
      "title": "feat(chat): hỗ trợ thả & hiển thị reaction tùy chỉnh (emoji / chữ ngắn)",
      "state": "CLOSED",
      "createdAt": "2026-12-10T17:03:04Z",
      "closedAt": "2026-12-22T18:11:15Z",
      "labels": [],
      "author": {
        "login": "twhunq",
        "name": "",
        "is_bot": false
      },
      "body": ""
    },
    {
      "number": 278,
      "title": "học tập ý tưởng bên app zalo",
      "state": "CLOSED",
      "createdAt": "2026-12-10T16:19:36Z",
      "closedAt": "2026-12-10T18:22:19Z",
      "labels": [],
      "author": {
        "login": "uchihasuke755-arch",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nhttps://github.com/todo-laterx/zalux-r/issues\nidk, thay vì code tay ta có thể phát triển những ý tưởng mà app zalo bản rust này đang sài.\nTôi thấy có vài cái bản zalux nó y hệt ctdozlite ko biết là có thật ko.\n\n### Proposal\n\nnot \n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 277,
      "title": "feat(<scope>):  In trực tiếp ảnh từ trong zlite",
      "state": "CLOSED",
      "createdAt": "2026-12-10T02:28:58Z",
      "closedAt": "2026-12-15T16:10:22Z",
      "labels": [],
      "author": {
        "login": "amm119",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nMình cần in khá nhiều ảnh từ zalo, mỗi lần muốn in phải lưu về máy rồi mở = app preview rồi mới bắt đầu in được, mình muốn chuột phải vào tấm hình có thể in ngay từ zlite\n\n### Proposal\n\npop-up windown print chỉ cần những option cơ bản : \n- size giấy\n- orientation\n- option fit fullpage/fit in page\n\n\n"
    },
    {
      "number": 267,
      "title": "bug: Chọn thư mục tải về nhưng file được lưu ở nơi khác",
      "state": "CLOSED",
      "createdAt": "2026-12-07T13:34:03Z",
      "closedAt": "2026-12-10T18:36:36Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Vị trí: [src/gui/worker.rs:6850–6852](https://github.com/ctdoteam1110/ctdozlite/blob/1f230a4a8cc454c233a2e4767a250d5f7f5a1778/src/gui/worker.rs#L6850-L6852); cài đặt vẫn lưu đường dẫn tại modals.rs:5275–5285 và lệnh tải truyền nó ở workspace.rs:7904–7907.\n\nTái hiện: chọn một thư mục tải file riêng trong Cài đặt; tải tài liệu trong chat. File được ghi vào storage_root/media/<uin>/files thay vì thư mục vừa chọn. Nút mở thư mục tải trong cài đặt vẫn mở đường dẫn đã chọn, khiến người dùng không thấy file tải.\n\nXác minh: tham số download_dir bị bỏ rõ ràng bằng “let _ = download_dir”; target_dir luô"
    },
    {
      "number": 266,
      "title": "[Feature Request] Cho phép đặt tên gợi nhớ (Nickname / Alias) cho người dùng khác",
      "state": "CLOSED",
      "createdAt": "2026-12-07T07:00:46Z",
      "closedAt": "2026-12-07T16:08:23Z",
      "labels": [],
      "author": {
        "login": "hbtungg",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n**Mô tả tính năng (Feature Description)**\nĐề xuất bổ sung tính năng cho phép người dùng tự đặt **Tên gợi nhớ (Nickname / Alias)** cho bạn bè hoặc khách hàng trên `ctdozlite` (chỉ hiển thị phía người đặt).\n\n**Vấn đề / Nhu cầu thực tế (Problem / Use Case)**\nKhi làm việc với khách hàng hoặc đối tác trên Zalo, người dùng thường có thói quen đổi tên gợi nhớ theo cấu trúc `Tên + Số điện thoại` hoặc `Tên + Công ty/Dự án` để dễ phân biệt và tra cứu nhanh. Ngoài ra, nhiều người dùng đặt tên hiển thị gốc bằng ký tự đặc biệt hoặc trùng tên nhau, gây khó khăn khi tìm kiếm trong danh sách hội "
    },
    {
      "number": 265,
      "title": "[Feature Request] Hỗ trợ tính năng Ghim tin nhắn (Pinned Messages) trong cuộc trò chuyện",
      "state": "CLOSED",
      "createdAt": "2026-12-07T06:58:16Z",
      "closedAt": "2026-12-07T16:08:27Z",
      "labels": [],
      "author": {
        "login": "hbtungg",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n**Mô tả tính năng (Feature Description)**\nĐề xuất bổ sung tính năng **Ghim tin nhắn (Pinned Messages)** cho cả đoạn chat cá nhân (1-1) và nhóm chat trên `ctdozlite`.\n\n**Vấn đề / Nhu cầu thực tế (Problem / Use Case)**\nTrong các cuộc hội thoại công việc hoặc nhóm đông người, những tin nhắn quan trọng (thông báo, link tài liệu, lịch họp, thông tin tài khoản...) rất dễ bị trôi mất khi có nhiều tin nhắn mới. Việc phải cuộn lên tìm lại hoặc dùng thanh tìm kiếm gây mất thời gian.\n\n### Proposal\n\n**Đề xuất cách hoạt động (Proposed Solution)**\n- Cho phép chuột phải vào một tin nhắn (hoặc bấ"
    },
    {
      "number": 263,
      "title": "bug: đã đọc hết tin nhắn nhưng thông báo vẫn báo trên window 11",
      "state": "CLOSED",
      "createdAt": "2026-12-06T13:58:01Z",
      "closedAt": "2026-12-12T09:46:11Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": ""
    },
    {
      "number": 261,
      "title": "[Bug] UI remains in Vietnamese when switching language to English (v0.1.5)",
      "state": "CLOSED",
      "createdAt": "2026-12-05T13:40:20Z",
      "closedAt": "2026-12-18T11:45:36Z",
      "labels": [],
      "author": {
        "login": "Lexus101987",
        "name": "",
        "is_bot": false
      },
      "body": "### Describe the bug\nWhen switching the language to **English** in Settings, the UI stays in Vietnamese even after restarting the app.\n\n### Steps to reproduce\n1. Open `ctdozlite` (`v0.1.5`).\n2. Go to **Settings** (Cài đặt) and select **English**.\n3. Fully exit the app (including from the system tray) and reopen it.\n\n### Expected behavior\nThe interface labels and menus should update to English.\n\n### Actual behavior\nThe language setting saves as English, but the GUI remains completely in Vietnamese.\n\n### Environment\n- **ctdozlite version:** v0.1.5\n- **OS:** Windows 10 LTSC\n\n### Additional contex"
    },
    {
      "number": 251,
      "title": "Native ZaloData import reports 0 messages on Windows v0.1.5",
      "state": "CLOSED",
      "createdAt": "2026-12-02T14:35:36Z",
      "closedAt": "2026-12-21T12:44:01Z",
      "labels": [],
      "author": {
        "login": "xuan2261",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường và vấn đề\n\n- Windows; CTDOZLite v0.1.5.\n- Nguồn: bản sao dữ liệu ZaloData native từ Zalo PC đã gỡ cài đặt.\n- Cấu trúc Database/_production/{account}/Core/Message, Index.db và Local Storage được bảo tồn.\n- Không có bản xuất .zdb hoặc .zl.zip được tìm thấy trong các thư mục đã kiểm tra.\n\n## Tái hiện\n\n1. Mở Cài đặt > Nhập lịch sử tin nhắn.\n2. Chọn thư mục ZaloData native.\n3. Kết quả ở bản gốc: 0 tin nhắn được nhập. Thử trên một mẫu 5 database cũng không phục hồi được tin nhắn.\n\n## Bằng chứng chẩn đoán\n\n- Tổng số Message DB: 9.111.\n- Header SQLite chuẩn: 0; header không chuẩn: 9.109;"
    },
    {
      "number": 250,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-12-02T10:16:38Z",
      "closedAt": "2026-12-12T10:03:17Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "nguyennvu2006",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 25H2\n- **Phiên bản `ctdozlite`:0.1.5\n- **Chế độ chạy:** em bật lên bình thường , cài bằng file ctdozlite-0.1.5-setup-windows-x86_64.exe\nLỗi :không gửi thông báo đồng bộ về điên thoại"
    },
    {
      "number": 246,
      "title": "bug: Xem trước file Office giải nén zip không giới hạn, file zip bomb làm app tràn RAM",
      "state": "CLOSED",
      "createdAt": "2026-12-01T11:52:01Z",
      "closedAt": "2026-12-03T13:37:34Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Môi trường\nPhiên bản ctdozlite: 0.1.5 (mã nguồn tag v0.1.5)\nHệ điều hành: Mọi nền tảng\nChế độ chạy: GUI (nút \"Xem trước\" trên bubble file đính kèm)\nMô tả\nread_zip_entry trong doc_preview.rs giải nén toàn bộ một entry trong file zip vào String bằng read_to_string, không dùng .take() và không kiểm tra file.size(). Hàm này được extract_docx, extract_xlsx_raw_xml và extract_pptx dùng. Giới hạn 10 MiB MAX_PREVIEW_BYTES trong download_preview_bytes chỉ áp dụng cho dữ liệu nén tải về, còn MAX_PREVIEW_CHARS chỉ được cắt sau khi đã trích xong (doc_preview.rs dòng 55). Vì vậy một file .docx/.pptx/.xlsx "
    },
    {
      "number": 245,
      "title": "bug: dùng nhiều ram bất thường khi mở app",
      "state": "CLOSED",
      "createdAt": "2026-12-01T04:51:34Z",
      "closedAt": "2026-12-07T17:52:48Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"2354\" height=\"487\" alt=\"image\" src=\"https://github.com/user-attachments/assets/7d88f7dd-70f1-49bf-a766-96f1e6598685\" />\n\nwin 11 26h2\n"
    },
    {
      "number": 244,
      "title": "feat(<scope>): <summary> Plugin Support",
      "state": "CLOSED",
      "createdAt": "2026-12-01T02:59:08Z",
      "closedAt": "2026-12-22T18:05:32Z",
      "labels": [],
      "author": {
        "login": "projecthorizon993",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nZalo Client missing lot of feature from mobile also some are needed like save recalled message or UI enhancement\n\n### Proposal\n\ntạo 1 Module plugin loader cho phép access vào những module UI và các Module logic cho gửi tin nhắn và  cơ sở dữ liệu \n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 236,
      "title": "fix(net): đồng bộ từ điện thoại không về dữ liệu khi máy không có Zalo PC (thiếu zproto WASM)",
      "state": "CLOSED",
      "createdAt": "2026-11-30T07:52:08Z",
      "closedAt": "2026-12-12T10:03:13Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nBấm **Bắt đầu đồng bộ** ở mục *Đồng bộ tin nhắn từ điện thoại* thì không có dữ liệu nào từ điện thoại về app. Theo log, Sync V2 không mở được phiên vì máy không có Zalo PC, nên không có file `libzproto_wasm_bg.*.wasm`. App chuyển sang V1 `pull_mobile_msg` (cmd 12000). Lệnh này trả `error_code=0` nhưng không có tin nào về.\n\n**Kỳ vọng:** đồng bộ được tin nhắn. Nếu chưa làm được thì app phải báo rõ trên giao diện là thiếu Zalo PC/WASM và hướng dẫn cách xử lý, không để người dùng tưởng là đồng bộ xong mà không có dữ liệu.\n\n## Reproduction\n1. Dùng máy Windows **chưa cài Zalo PC** (không "
    },
    {
      "number": 235,
      "title": "bug: Ứng dụng có thể báo xóa tài khoản thành công mặc dù dữ liệu chưa được xóa",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:37:04Z",
      "closedAt": "2026-12-01T17:07:59Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nHàm delete_saved_account() hiện bỏ qua kết quả trả về của các thao tác remove_file() và remove_dir_all().\n\nDo đó, ngay cả khi không thể xóa session, database hoặc thư mục dữ liệu, hàm vẫn trả về Ok(()).\n\nGiao diện có thể thông báo đã xóa tài khoản thành công mặc dù một phần dữ liệu vẫn còn trên thiết bị.\n\nVị trí mã nguồn\n\nsrc/account_manager.rs:587–599\n\nsrc/gui/modals.rs:8829–8834\n\nĐề xuất khắc phục\n\nXử lý lỗi khi xóa từng file.\n\nChỉ thông báo thành công khi dữ liệu cần xóa đã được xóa đầy đủ.\n\nPhân biệt lỗi file không tồn tại với lỗi quyền truy cập hoặc file đang được sử dụng.\n\n"
    },
    {
      "number": 234,
      "title": "bug: Tin nhắn hẹn giờ có thể bị kẹt ở trạng thái sending sau khi ứng dụng bị crash",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:33:01Z",
      "closedAt": "2026-12-03T12:55:28Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nHàm claim_due_scheduled_messages() chuyển trạng thái tin nhắn từ pending sang sending trước khi thực hiện gửi qua Zalo API.\n\nNếu ứng dụng bị crash hoặc bị đóng đột ngột trong quá trình gửi, tin nhắn có thể bị lưu ở trạng thái sending.\n\nSau khi khởi động lại, scheduler chỉ truy vấn các tin nhắn có trạng thái pending, dẫn đến tin nhắn bị bỏ qua trong những lần xử lý tiếp theo.\n\nVị trí mã nguồn\n\nsrc/scheduler.rs:426–475\n\nsrc/gui/worker.rs:1224–1302\n\nĐề xuất khắc phục\n\nBổ sung cơ chế khôi phục tin nhắn bị kẹt sau khi khởi động lại.\n\nLưu thời điểm bắt đầu gửi.\n\nKiểm tra trạng thái gửi"
    },
    {
      "number": 233,
      "title": "bug: Nguy cơ mất dữ liệu khi thay đổi thư mục lưu trữ",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:32:03Z",
      "closedAt": "2026-12-03T12:55:25Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nTrong hàm relocate_storage_root(), kết quả của copy_dir_recursive() bị bỏ qua trước khi gọi remove_dir_all() để xóa thư mục nguồn.\n\nNgoài ra, hàm copy_dir_recursive() cũng bỏ qua lỗi trả về từ std::fs::copy().\n\nĐiều này có thể khiến dữ liệu gốc bị xóa ngay cả khi quá trình sao chép sang thư mục mới chưa hoàn tất hoặc thất bại.\n\nVị trí mã nguồn\n- src/storage_manager.rs:161–178\n- src/storage_manager.rs:181–194\nẢnh hưởng\n\nCó nguy cơ mất ảnh, video, file đính kèm và dữ liệu media cục bộ khi thay đổi vị trí lưu trữ.\n\nĐề xuất khắc phục\n- Kiểm tra và xử lý đầy đủ lỗi sao chép.\n- Chỉ xóa"
    },
    {
      "number": 232,
      "title": "Bắt buộc xác minh SHA-256 đối với bản cập nhật",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:28:18Z",
      "closedAt": "2026-11-30T18:47:27Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nCơ chế cập nhật hiện tại có hỗ trợ xác minh SHA-256, tuy nhiên việc kiểm tra checksum vẫn mang tính tùy chọn.\n\nTrong trường hợp không có checksum, gói cập nhật vẫn có thể vượt qua quá trình kiểm tra dựa trên tên file, kích thước và magic bytes.\n\nNhững phương pháp kiểm tra này chưa đủ để xác minh tính toàn vẹn và tính xác thực của bản cập nhật.\n\nVị trí mã nguồn\n\nsrc/updater.rs:74–109\n\nsrc/updater.rs:186–193\n\nĐề xuất cải thiện\n\nBắt buộc xác minh SHA-256 trước khi cài đặt bản cập nhật.\n\nTừ chối cập nhật nếu không có thông tin xác minh hợp lệ.\n\nCân nhắc sử dụng chữ ký số hoặc signed "
    },
    {
      "number": 231,
      "title": "REST/MCP API có thể sử dụng database của tài khoản cũ sau khi chuyển tài khoản",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:27:25Z",
      "closedAt": "2026-12-01T17:07:55Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nKhi REST/MCP HTTP API được khởi động, đường dẫn database được xác định dựa trên tài khoản đang hoạt động tại thời điểm đó.\n\nTuy nhiên, khi người dùng chuyển sang tài khoản khác, session và database context của GUI được cập nhật, trong khi HTTP API dường như vẫn giữ đường dẫn database ban đầu.\n\nĐiều này có thể dẫn đến sự không đồng nhất giữa session và database, tiềm ẩn nguy cơ truy cập nhầm dữ liệu hội thoại giữa các tài khoản.\n\nVị trí mã nguồn\n\nsrc/gui/worker.rs:1206–1222\n\nsrc/gui/worker.rs:1998–2050\n\nsrc/api_mcp.rs:835–849\n\nĐề xuất cải thiện\n\nĐồng bộ session và đường dẫn databa"
    },
    {
      "number": 230,
      "title": "Race condition khi tải đồng thời nhiều file có cùng tê",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:26:47Z",
      "closedAt": "2026-12-01T17:07:50Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nTrong hàm write_unique_file(), ứng dụng kiểm tra sự tồn tại của file bằng exists() trước khi thực hiện ghi dữ liệu.\n\nTuy nhiên, hai thao tác kiểm tra và ghi file không được thực hiện một cách nguyên tử, có thể dẫn đến race condition dạng TOCTOU.\n\nKhi nhiều tác vụ tải file có cùng tên chạy đồng thời, chúng có thể lựa chọn cùng một đường dẫn, khiến dữ liệu bị ghi đè ngoài ý muốn.\n\nVị trí mã nguồn\n\nsrc/gui/worker.rs:5759–5787\n\nCách tái hiện đề xuất\n\nTìm hai file đính kèm khác nhau nhưng có cùng tên.\n\nTiến hành tải đồng thời cả hai file.\n\nKiểm tra xem cả hai file có được lưu đầy đủ h"
    },
    {
      "number": 229,
      "title": "Tối ưu mức sử dụng RAM khi tải file đính kèm",
      "state": "CLOSED",
      "createdAt": "2026-11-29T13:26:06Z",
      "closedAt": "2026-12-03T13:58:17Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "Mô tả vấn đề\n\nHiện tại, ctdozlite đọc toàn bộ nội dung file đính kèm vào RAM trước khi ghi xuống ổ đĩa thông qua resp.bytes().await.\n\nNgoài ra, giới hạn dung lượng 10 MB của chức năng xem trước tài liệu có thể chỉ được kiểm tra sau khi toàn bộ dữ liệu đã được tải vào RAM nếu máy chủ không cung cấp Content-Length.\n\nĐiều này có thể khiến ứng dụng tiêu tốn nhiều RAM, giảm độ phản hồi hoặc bị crash khi xử lý file có dung lượng lớn.\n\nVị trí mã nguồn\n\nsrc/gui/worker.rs:5727–5754\n\nsrc/gui/worker.rs:5886–5911\n\nĐề xuất cải thiện\n\nSử dụng streaming để tải từng phần dữ liệu trực tiếp xuống ổ đĩa.\n\nKiểm t"
    },
    {
      "number": 226,
      "title": "fix(ui): chặn mở nhiều cửa sổ GUI trên Windows",
      "state": "CLOSED",
      "createdAt": "2026-11-28T19:09:48Z",
      "closedAt": "2026-11-29T14:06:13Z",
      "labels": [],
      "author": {
        "login": "DPhngNam",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nTrên Windows, mở ctdozlite lần thứ hai (double-click exe lần nữa) sẽ tạo thêm một tiến trình GUI thứ hai dùng chung thư mục dữ liệu, thay vì đưa cửa sổ đang chạy lên trước. Hai tiến trình cùng ghi vào cùng `messages.db` (SQLite) và `session.json`, nên có nguy cơ hỏng dữ liệu hoặc lệch trạng thái đồng bộ.\n\nMong muốn: giống Linux/macOS (PR #182), lần mở thứ hai chỉ hiện lại cửa sổ đang chạy rồi thoát.\n\nLý do tôi nghĩ đây là lỗi chứ không chỉ là \"thiếu tính năng\": tài liệu `docs/TINH_NANG.md` ghi tính năng này là \"planned\" cho Windows, và PR #182 chỉ phủ Linux/macOS.\n\n## Reproduction\n"
    },
    {
      "number": 224,
      "title": "GUI history import cannot read Zalo PC `*_zmessage.zdb` exports; can import another account's data and produces mojibake",
      "state": "CLOSED",
      "createdAt": "2026-11-28T09:07:32Z",
      "closedAt": "2026-12-02T14:26:18Z",
      "labels": [],
      "author": {
        "login": "Subgeneric",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nSettings → Đồng bộ tin nhắn → Chọn file hoặc thư mục để nhập does not work with Zalo PC's newer JSON-lines export format, and has no guard against importing another account's export into the currently active account.\n\n### Reproduction\n\n\n1. Export messages from Zalo PC into a folder containing:\n   - `<uin>_zmessage.zdb`\n   - `<uin>_zconversation.zdb`\n2. In ctdozlite, open Settings → Đồng bộ tin nhắn → Chọn file hoặc thư mục để nhập.\n3. Select that folder, or select an encrypted `backup.zl.zip`.\n\n### Area\n\nauth\n\n### Server error_code (if any)\n\n_No response_\n\n### Environment\n\n- ctdoz"
    },
    {
      "number": 223,
      "title": "Đề xuất đổi tên dự án thành Ralo",
      "state": "CLOSED",
      "createdAt": "2026-11-28T07:17:54Z",
      "closedAt": "2026-12-14T14:31:54Z",
      "labels": [],
      "author": {
        "login": "zenfas",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n1) Cái tên hiện tại khó đọc khó nhớ với nhiều người \n2) Rust +  Zalo => Ralo\n\n### Proposal\n\nTên ngắn gọn dễ nhớ như Zalo\n\n### Evidence\n\n_No response_\n\n### Context\n\nĐổi tên"
    },
    {
      "number": 222,
      "title": "sync v2 (iPhone): chỉ lấy hội thoại đã có trên máy, thiếu tin cũ, người gửi có thể sai",
      "state": "CLOSED",
      "createdAt": "2026-11-28T06:52:28Z",
      "closedAt": "2026-12-12T10:03:30Z",
      "labels": [],
      "author": {
        "login": "nguyenphivn",
        "name": "",
        "is_bot": false
      },
      "body": "Mình đang làm phần Sync v2 cho một client Zalo khác và đã chạy thử với iPhone thật. Đọc `src/history_sync.rs` và `src/chat.rs` ở `1a9215a`, mình thấy vài chỗ có thể là nguyên nhân của #221 (\"sync vẫn không đầy đủ mấy chat cũ\"). Mình ghi lại những gì đo được để các bạn tham khảo.\n\n**1. Chỉ hỏi những hội thoại đã có trên máy**\n\n`resolve_thread_partitions` lấy partition từ danh sách thread trên máy, rồi gửi tất cả trong một lệnh 590. Hội thoại nào máy chưa có thì không bao giờ được hỏi tới. Zalo PC làm hai bước:\n- một phiên `type: conversation` (một query `partition: \"\"`) để điện thoại trả về dan"
    },
    {
      "number": 221,
      "title": "bug: sync chat",
      "state": "CLOSED",
      "createdAt": "2026-11-28T05:53:12Z",
      "closedAt": "2026-12-12T10:03:27Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "trashcan9292",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Win10 22h2 build 19045.\n- **Phiên bản `ctdozlite`:** 0.1.4\n- **Chế độ chạy:** GUI\n\nhầu như đã có thể main dùng app này nhưng mà sync vẫn k đầy đủ mấy chat cũ,..\n\n## Log\n** i dont know **"
    },
    {
      "number": 220,
      "title": "bug: screenshot/picture send through clipboard (wintoes,",
      "state": "CLOSED",
      "createdAt": "2026-11-28T05:50:15Z",
      "closedAt": "2026-12-03T13:58:19Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "trashcan9292",
        "name": "",
        "is_bot": false
      },
      "body": "[clean.log](https://github.com/user-attachments/files/35540280/clean.log)\n\n## Môi trường\n- **Hệ điều hành:** Win10 22h2 build 19045.\n- **Phiên bản `ctdozlite`:** 0.1.4\n- **Chế độ chạy:** GUI\n\npaste ảnh từ clipboard và bị dupe tận gửi 2 lần (nếu bằng bàn phím, còn paste thủ công thì k bị, win+v lên menu r click paste lên thì 1 ảnh bth)\n\nđể ý: nếu ctrl+v và nó tự paste thì k có bị gì hết, nhưng mà click một cái vô textbox để chat r paste thì bị^^"
    },
    {
      "number": 219,
      "title": "bug: khi minimize lại xuất hiện thanh đen ngang trên màn",
      "state": "CLOSED",
      "createdAt": "2026-11-28T03:19:04Z",
      "closedAt": "2026-11-30T18:22:10Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"523\" height=\"264\" alt=\"image\" src=\"https://github.com/user-attachments/assets/3efb37fb-1acc-4287-bc2d-310d40f9a050\" />"
    },
    {
      "number": 218,
      "title": "bug: hit box ko xác với thực tế",
      "state": "CLOSED",
      "createdAt": "2026-11-28T01:22:41Z",
      "closedAt": "2026-12-07T17:52:45Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 11 26h2\nhitbox ko xác với thực tế phải click đúng chỗ thì mới được\n[\n\n<img width=\"2560\" height=\"1920\" alt=\"23b1e2c7784af814a15b\" src=\"https://github.com/user-attachments/assets/18a5280f-f0f2-4cf9-9112-dac0f893528b\" />\n\n"
    },
    {
      "number": 217,
      "title": "bug: ảnh không load được trên bản mới",
      "state": "CLOSED",
      "createdAt": "2026-11-28T01:21:21Z",
      "closedAt": "2026-12-07T17:52:42Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 11 26h2\nbản mới ảnh trong group ko hiện chỉ hiện đang tải ảnh \nmạng lan rất mạnh không phải lí do mạng yếu\n\n<img width=\"894\" height=\"596\" alt=\"image\" src=\"https://github.com/user-attachments/assets/8bb79973-54fd-47fe-adab-5b566d1eb574\" />"
    },
    {
      "number": 216,
      "title": "bug: lỗi icon cửa sổ",
      "state": "CLOSED",
      "createdAt": "2026-11-28T01:15:23Z",
      "closedAt": "2026-12-07T17:52:38Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 26h2 \n\n<img width=\"654\" height=\"96\" alt=\"image\" src=\"https://github.com/user-attachments/assets/50817e30-2402-4416-933c-dd5b7566ad7c\" />"
    },
    {
      "number": 215,
      "title": "bug: thanh tiến trình cập nhật",
      "state": "CLOSED",
      "createdAt": "2026-11-28T01:12:34Z",
      "closedAt": "2026-12-07T17:52:35Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 11 26h2 \nbug lỗi icon tiến trình tải cập nhật\n\n<img width=\"934\" height=\"61\" alt=\"image\" src=\"https://github.com/user-attachments/assets/dbf2c2f3-8f1a-48d0-92ef-7897962b9756\" />"
    },
    {
      "number": 214,
      "title": "bug: Không thấy có tính năng local pass",
      "state": "CLOSED",
      "createdAt": "2026-11-27T16:54:32Z",
      "closedAt": "2026-11-30T18:22:14Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "lazyboyvn",
        "name": "",
        "is_bot": false
      },
      "body": "Mong bạn phát triển tính năng local pass giống telegram để tự động khoá zalo bằng pass work local"
    },
    {
      "number": 211,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-25T06:49:25Z",
      "closedAt": "2026-11-27T14:24:38Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "NeilllDev",
        "name": "",
        "is_bot": false
      },
      "body": "# [Bug] Crash khi nhấn đúp vào tin nhắn để chọn; ảnh load bị giật và màn hình nhấp nháy\n## Môi trường\n- **Hệ điều hành:** Windows 10 22H2\n- **Phiên bản `ctdozlite`:** 0.1.3\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n\n### Lỗi 1: Crash khi nhấn đúp vào tin nhắn\n1. Mở ứng dụng ở chế độ GUI và vào một cuộc trò chuyện bất kỳ.\n2. Nhấn đúp (double-click) vào một tin nhắn để chọn nó.\n3. Ứng dụng bị crash (tự thoát / đứng hình / văng ra).\n\n### Lỗi 2: Ảnh load giật và màn hình nhấp nháy\n1. Mở một cuộc trò chuyện có chứa hình ảnh.\n2. Cuộn lên/xuống hoặc chờ ảnh tải.\n3. Ảnh hiển thị giật giật,"
    },
    {
      "number": 206,
      "title": "bug: giao diện bị giật và ai đó nhắc lại hình ảnh, dễ bị crash",
      "state": "CLOSED",
      "createdAt": "2026-11-24T14:10:22Z",
      "closedAt": "2026-12-03T12:55:31Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "uchihasuke755-arch",
        "name": "",
        "is_bot": false
      },
      "body": "\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 24H2 \n- **Phiên bản `ctdozlite`:** v.0.1.3\n\n## Các bước tái hiện\nphần giao diện bị giật:\n\nhttps://github.com/user-attachments/assets/d0eb0f69-e15b-45c3-a9ff-a545adf68ece\n\nphần hình ảnh: \n<img width=\"1125\" height=\"467\" alt=\"image\" src=\"https://github.com/user-attachments/assets/6b00dfb2-4be3-4bb1-b4a3-919027b6fbfd\" />\n\nphần crash: rất dễ bị crash khi vừa gọi và sài ứng dụng hoặc đôi khi bị cash mà ko hiểu\nhttps://drive.google.com/file/d/1XTINyI6cntAVPf0Nv8FmPLH8uIs9Dj0g/view?usp=drive_link\n\n## Mong muốn\nhết giật \nhết crash\nvới phần hình ảnh"
    },
    {
      "number": 205,
      "title": "bug: thông báo. phần ẩn/ hiện icon vàng, tính năng bật thông báo",
      "state": "CLOSED",
      "createdAt": "2026-11-24T13:48:33Z",
      "closedAt": "2026-11-24T17:12:40Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "uchihasuke755-arch",
        "name": "",
        "is_bot": false
      },
      "body": "\n## Môi trường\n- **Hệ điều hành:**  Windows 11 24H2 \n- **Phiên bản `ctdozlite`:** v.0.1.3\n\nvideo lỗi: https://drive.google.com/drive/folders/1v4BvmITxTE01m0eEI9iIWUPKkEM7oXa5?usp=sharing\n\n## báo cáo và mô tả lỗi\n\nPhần nào đã fix được tắt, mở thông báo so với bản 0.1.2\n     Nhưng lỗi xuất hiện khi tắt/ mở thông báo một nhóm. Tất cả các nhóm đều mất  icon tắt thông báo (màu vàng). Trong video \n            -> Để hiện icon tắt thông báo (màu vàng) lại phải đăng xuất, tắt ứng dụng rồi mở lại đợi 5s mới hiện.\n     Khi nhóm ban đầu đã tắt thông báo thì ko có nút bật lại thông báo\n          -> phải ch"
    },
    {
      "number": 204,
      "title": "bug: Lỗi UI",
      "state": "CLOSED",
      "createdAt": "2026-11-24T09:26:48Z",
      "closedAt": "2026-11-27T14:24:44Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 Pro for Workstations 26H2 build 26300.10075\n- **Phiên bản `ctdozlite`:** v0.1.3\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Lỗi\n**I. App update tin nhắn lên UI.**\n\nhttps://github.com/user-attachments/assets/54740e4f-4645-4759-beab-faba07acf25d\n\n"
    },
    {
      "number": 203,
      "title": "bug: Tắt thông báo nhóm chat (wintoes 10 22h2 build 19045, ctdozlite ver 0.1.3)",
      "state": "CLOSED",
      "createdAt": "2026-11-24T09:19:13Z",
      "closedAt": "2026-11-24T17:12:37Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "trashcan9292",
        "name": "",
        "is_bot": false
      },
      "body": "group chat:\n<img width=\"514\" height=\"1282\" alt=\"image\" src=\"https://github.com/user-attachments/assets/679aa27e-c8b6-4f95-aa91-13d336f5ffff\" />\nuser bình thường: \n<img width=\"507\" height=\"233\" alt=\"image\" src=\"https://github.com/user-attachments/assets/43043068-815d-4873-98ad-c95f5cc23c6f\" />\n\nplot twist mà dev k muốn biết: tắt thông báo group trên app này xong qua app bên kia thì nhận là tắt thông báo rồi, và bên app này không nhận và thông báo ầm ầm, xong rồi tự nhiên đơ 1 hồi tắt mở lại thì app này nó lại tắt thông báo như thường??\n\nlog:\nC:\\Users\\Administrator>C:\\Users\\Administrator\\AppData"
    },
    {
      "number": 202,
      "title": "bug: Vẫn lỗi đồng bộ ở bản mới.",
      "state": "CLOSED",
      "createdAt": "2026-11-24T05:27:19Z",
      "closedAt": "2026-12-03T12:55:35Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 Pro for Workstations 26H2 build 26300.10075\n- **Phiên bản `ctdozlite`:** v0.1.3\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Vào cài đặt của App.\n2. Chọn mục Đồng bộ tin nhắn.\n3. Nhấn nút Bắt đầu đồng bộ ở mục Đồng bộ tin nhắ"
    },
    {
      "number": 201,
      "title": "bug: bản mới 0.1.3 vẫn bị lỗi đồng bộ tin nhắn ở lỗi -1 và chỉ chạy đến 70%",
      "state": "CLOSED",
      "createdAt": "2026-11-23T15:00:20Z",
      "closedAt": "2026-11-30T18:23:44Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "jaypham123",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 26H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 200,
      "title": "bug: không đồng bộ được tin nhắn chỉ đừng ở 10%",
      "state": "CLOSED",
      "createdAt": "2026-11-23T12:45:07Z",
      "closedAt": "2026-11-23T14:48:19Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "jaypham123",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 199,
      "title": "bug: tắt thông báo bị lỗi ,",
      "state": "CLOSED",
      "createdAt": "2026-11-23T06:12:49Z",
      "closedAt": "2026-11-23T12:03:45Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "doulinggo2-lgtm",
        "name": "",
        "is_bot": false
      },
      "body": "khi tắt thông báo nhóm thì ko tắt được ,đồng bộ tin nhắn cũng v"
    },
    {
      "number": 198,
      "title": "bug: App tải xong tắt đi nhưng không mở lại được",
      "state": "CLOSED",
      "createdAt": "2026-11-22T15:09:24Z",
      "closedAt": "2026-12-03T12:55:39Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "AndrewMANBYTE",
        "name": "",
        "is_bot": false
      },
      "body": "Ctdozlite vừa cài xong, lúc cài xong mở lên bình thường nhưng lúc thoát ra mở lại ko lên. Vào TaskMGR thấy ctdozlite lên xong lại tắt. Vào file root của ctdozlite, xoá session mới mở được. Hệ Điều Hành: Windows 11 Pro (Canary Build). Ctdozlite VER: v0.1.2"
    },
    {
      "number": 197,
      "title": "feature request: video",
      "state": "CLOSED",
      "createdAt": "2026-11-22T13:58:29Z",
      "closedAt": "2026-11-22T19:41:03Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "trashcan9292",
        "name": "",
        "is_bot": false
      },
      "body": "tạ ơn nếu có ai đó làm tính năng kéo file video thì gửi dạng video chứ k phải dạng file"
    },
    {
      "number": 196,
      "title": "bug: Các Mini App gửi ảnh bị lỗi",
      "state": "CLOSED",
      "createdAt": "2026-11-22T02:23:12Z",
      "closedAt": "2026-11-23T12:04:01Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "KgamingVN1135",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"376\" height=\"106\" alt=\"Screenshot 2026-11-22 091813\" src=\"https://github.com/user-attachments/assets/7ca32a64-1721-43ea-a975-70271a2620cc\" />\n\n## Môi trường\n- **Hệ điều hành:** Windows 10 Pro 22h2\n- **Phiên bản `ctdozlite`:** Native v0.1.2\n- **Chế độ chạy:** \n\n## Các bước tái hiện\n1. Chọn vào các tin nhắn của Mini App (vd:Wintel, VIB,...)\n\n"
    },
    {
      "number": 195,
      "title": "bug: giao diện",
      "state": "CLOSED",
      "createdAt": "2026-11-21T04:48:35Z",
      "closedAt": "2026-11-22T19:22:57Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 11 26h2 bug giao diện \n\n<img width=\"682\" height=\"92\" alt=\"image\" src=\"https://github.com/user-attachments/assets/9137408f-0b06-4973-be6f-855c6dadf6b0\" />"
    },
    {
      "number": 183,
      "title": "bug: lượng RAM sử dụng vẫn khá cao so với bản Zalo Desktop chính thức, ứng dụng tự động bị tắt (chưa rõ nguyên nhân). Kèm một số trải nghiệm UX",
      "state": "CLOSED",
      "createdAt": "2026-11-18T07:34:37Z",
      "closedAt": "2026-11-23T12:49:13Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "BuiTrungKien333",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"1099\" height=\"196\" alt=\"image\" src=\"https://github.com/user-attachments/assets/e69c2fdd-5f67-4104-8f8b-54545448f84e\" />\n\n<img width=\"987\" height=\"139\" alt=\"image\" src=\"https://github.com/user-attachments/assets/e15f2bc1-6a5c-4483-a262-a91f2039fc41\" />\n\n<img width=\"365\" height=\"80\" alt=\"image\" src=\"https://github.com/user-attachments/assets/8cad3577-246e-4cad-b80b-e0bae2bbc20c\" />\n\nUX: bộ gõ phím tiếng việt trên bản windown còn khá chậm và đơ nhẹ, nên bỏ phần bôi đen khi gõ tiếng việt, nút gửi phải ấn enter 2 lần mới gửi được (lần enter 1: bỏ phần chữ bôi đen, lần enter 2: mới bắt đ"
    },
    {
      "number": 164,
      "title": "bug: tat thong bao ca nhan, nhom",
      "state": "CLOSED",
      "createdAt": "2026-11-17T03:24:32Z",
      "closedAt": "2026-11-22T19:13:26Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "uchihasuke755-arch",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành: Windows 11 23H2)\n- **Phiên bản `ctdozlite`:** native v0.1.2\n- **Chế độ chạy:** em cài bản: 'ctdozlite-0.1.2-setup-windows-x86_64'\n\n## Các bước tái hiện\n1. Phần bật, tắt thông báo của cá nhân. nhóm\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Ban đầu"
    },
    {
      "number": 160,
      "title": "bug: âm thanh chất lượng thấp hơn zalo bản thường",
      "state": "CLOSED",
      "createdAt": "2026-11-16T13:24:03Z",
      "closedAt": "2026-12-14T13:43:55Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "hmk-25",
        "name": "",
        "is_bot": false
      },
      "body": ""
    },
    {
      "number": 158,
      "title": "Fix lại giao diện",
      "state": "CLOSED",
      "createdAt": "2026-11-16T08:04:34Z",
      "closedAt": "2026-11-22T19:11:36Z",
      "labels": [],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nGiao diện nhiều chỗ chưa tối ưu, gây khó đọc,...\n\n<img width=\"1919\" height=\"1001\" alt=\"image\" src=\"https://github.com/user-attachments/assets/809ca771-2c61-4474-b981-4615cb7de511\" />\n\n<img width=\"335\" height=\"787\" alt=\"image\" src=\"https://github.com/user-attachments/assets/7a0e371c-3c3c-4564-a69b-2950e0c4b4a0\" />\n\n### Proposal\n\nChỉnh lại giao diện 1 chút cho phù hợp.Nhất là menu biểu tượng cảm xúc. Với danh sách thành viên, dev nên cho nút scale danh sách ra để xem dễ hơn.\n"
    },
    {
      "number": 157,
      "title": "Thêm mã khoá bảo mật để có thể khoá Zalo tránh đọc lén. ( Mong dev đọc kĩ đừng vội cho đề xuất trùng lặp )",
      "state": "CLOSED",
      "createdAt": "2026-11-16T07:46:33Z",
      "closedAt": "2026-11-27T14:24:34Z",
      "labels": [],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nThêm mã khoá bảo mật để có thể khoá Zalo tránh đọc lén.\n\n### Proposal\n\nĐã có 1 người dùng đề xuất tính năng này #110 ,mong dev sẽ thực hiện theo bạn ấy .Nhưng tôi muốn tính năng này thuận tiện hơn Zalo, đó là đóng cửa sổ app là nó tự khoá luôn thay vì phải thêm 1 thao tác như Zalo gốc.\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 156,
      "title": "bug: Tường nhà/Nhật kí bạn bè",
      "state": "CLOSED",
      "createdAt": "2026-11-16T07:38:10Z",
      "closedAt": "2026-11-27T14:24:48Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 Pro for Workstations 26H2 build 26300.9974\n- **Phiên bản `ctdozlite`:** v0.1.2\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Vào mục Tường nhà/Nhật kí bạn bè.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Ảnh bị Scale quá mức"
    },
    {
      "number": 155,
      "title": "bug: Không đồng bộ được tin nhắn.",
      "state": "CLOSED",
      "createdAt": "2026-11-16T07:31:26Z",
      "closedAt": "2026-11-23T14:48:15Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "kaiserdevondo",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 Pro for Workstations 26H2 build 26300.9974\n- **Phiên bản `ctdozlite`:** v0.1.2\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Vào cài đặt của App\n2. Chọn mục Đồng bộ tin nhắn\n3. Nhấn nút Bắt đầu đồng bộ ở mục Đồng bộ tin nhắn t"
    },
    {
      "number": 151,
      "title": "fix(net): Sửa lỗi gửi yêu cầu đồng bộ Sync V2 về điện thoại và đường dẫn log trên Windows",
      "state": "CLOSED",
      "createdAt": "2026-11-15T05:54:07Z",
      "closedAt": "2026-11-15T09:22:10Z",
      "labels": [],
      "author": {
        "login": "nguyenhoclaptrinh",
        "name": "",
        "is_bot": false
      },
      "body": "Yêu cầu đồng bộ tin nhắn Sync V2 không hiển thị thông báo trên điện thoại\n\n## Tái hiện\n1. Vào Cài đặt, chọn tab Đồng bộ tin nhắn.\n2. Bấm 'Bắt đầu đồng bộ'.\n3. Zalo trên điện thoại không hiện popup xác nhận đồng bộ; giao diện dừng ở 10% và báo hết thời gian chờ sau 90 giây.\n\n## Nguyên nhân\n- `request_phone_sync_v2_http` tại `src/chat.rs:8867` gửi danh sách phân vùng lớn qua query string của HTTP GET, vượt giới hạn độ dài URL (lỗi HTTP 414).\n- `src/logger.rs:154` ghi log đồng bộ vào `/tmp/sync_debug.log`, bị nuốt log trên Windows do không tồn tại thư mục /tmp.\n- Gói CMD 590 ban đầu gửi truy vấn "
    },
    {
      "number": 150,
      "title": "fix(ui): Triệt tiêu hiện tượng nháy cửa sổ console khi tải thumbnail media trên Windows",
      "state": "CLOSED",
      "createdAt": "2026-11-15T05:53:53Z",
      "closedAt": "2026-11-15T09:24:24Z",
      "labels": [],
      "author": {
        "login": "nguyenhoclaptrinh",
        "name": "",
        "is_bot": false
      },
      "body": "Hiện tượng nháy cửa sổ console khi duyệt tin nhắn nhóm trên Windows\n\n## Tái hiện\n1. Mở 'Cloud của tôi' hoặc bất kỳ cuộc trò chuyện nào.\n2. Bấm vào một nhóm có tin nhắn video hoặc sticker động.\n3. Xuất hiện cửa sổ conhost.exe / cmd.exe màu đen nháy lên trong khoảng 100ms rồi biến mất khi trích xuất thumbnail.\n\n## Nguyên nhân\nHàm `extract_first_video_frame` tại `src/gui/worker.rs:4938` gọi `ffmpeg` thiếu cờ `CREATE_NO_WINDOW` (`0x0800_0000`).\n\n## Tiêu chí nghiệm thu\n- Không còn nháy cửa sổ cmd khi mở nhóm có video hoặc sticker.\n- Cờ tiến trình được bọc an toàn dưới `#[cfg(target_os = \"windows\")]"
    },
    {
      "number": 147,
      "title": "bug: Tính năng đồng bộ tin nhắn từ điện thoại bị lỗi không hoạt động",
      "state": "CLOSED",
      "createdAt": "2026-11-13T13:34:04Z",
      "closedAt": "2026-11-15T02:33:54Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "nguyenhoclaptrinh",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 26H2 \n- **Phiên bản `ctdozlite`:** v0.1.1\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. Mở Zalo và đăng nhập mới\n2. Mở cài đặt\n3. Nhấn nút đồng bộ tin nhắn từ điện thoại ngay\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Lỗi không thể "
    },
    {
      "number": 146,
      "title": "bug: Fix tình trạng thông báo đã đọc hiện đi hiện lại",
      "state": "CLOSED",
      "createdAt": "2026-11-13T10:11:32Z",
      "closedAt": "2026-11-15T02:34:18Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "vudubai-2026",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Arch Linux\n- **Phiên bản `ctdozlite`:** v0.1.1\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. Mở app\n2. Thông báo đọc r hiện lại\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** thông báo đã đọc hiện đi hiện lạilại\n- **Kỳ vọng:** chỉ hiện thông báo m"
    },
    {
      "number": 141,
      "title": "regression: Mất tính năng chống thu hồi tin nhắn (Anti-Recall) ở bản cập nhật mới",
      "state": "CLOSED",
      "createdAt": "2026-11-13T06:27:58Z",
      "closedAt": "2026-11-15T02:34:21Z",
      "labels": [],
      "author": {
        "login": "Lean-Duong",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 10 (bản 64-bit)\n- **Phiên bản `ctdozlite`:** bản cập nhật mới nhất (sau khi PR #78 được merge ngày 06/11/2026) — người dùng sẽ bổ sung số phiên bản chính xác nếu cần\n- **Chế độ chạy:** GUI (`--gui`)\n- **Người báo cáo:** @Lean-Duong\n\n## Các b"
    },
    {
      "number": 139,
      "title": "feat(install): Hỗ trợ AUR và FlatHub",
      "state": "CLOSED",
      "createdAt": "2026-11-13T03:31:31Z",
      "closedAt": "2026-12-01T03:05:20Z",
      "labels": [],
      "author": {
        "login": "Shigure-Ruiseki",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nCó thể tải và cập nhật ở Arch đơn giản và nhanh hơn.\n\n### Proposal\n\nNhư title.\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 138,
      "title": "bug: Chat chưa tag tên được, chưa ghim tin nhắn lên được, không xoá nhóm được, không thu hồi tin nhắn được, file chia sẻ đi người được chia sẻ sẽ không đọc được file",
      "state": "CLOSED",
      "createdAt": "2026-11-13T03:21:46Z",
      "closedAt": "2026-12-03T12:55:42Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "dinhhanh37k14-code",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 135,
      "title": "bug: CPU 100%",
      "state": "CLOSED",
      "createdAt": "2026-11-12T04:27:55Z",
      "closedAt": "2026-11-13T02:04:04Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "waynenguyen2212",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"670\" height=\"319\" alt=\"1K770360V_448BDM\" src=\"https://github.com/user-attachments/assets/01713b20-0f63-4167-8371-f4d9ddc02e20\" />\nBản 0.1.1 ăn CPU quá nhiều"
    },
    {
      "number": 133,
      "title": "feat(<scope>): <summary> bị lỗi UI khi active search",
      "state": "CLOSED",
      "createdAt": "2026-11-11T12:29:44Z",
      "closedAt": "2026-11-11T18:29:38Z",
      "labels": [],
      "author": {
        "login": "tinzisreal",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n<img width=\"511\" height=\"82\" alt=\"image\" src=\"https://github.com/user-attachments/assets/3fd1052b-1595-41bd-be94-10c3d3b23729\" />\n\n### Proposal\n\nbị lỗi UI khi active search\n\n<img width=\"511\" height=\"82\" alt=\"image\" src=\"https://github.com/user-attachments/assets/1bad0f32-cde4-4990-a55e-2716c6cdb3c9\" />\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 131,
      "title": "bug(gui): avatar liên hệ/nhóm bị phóng to và cắt xén nội dung (chủ yếu avatar mặc định của Zalo)",
      "state": "CLOSED",
      "createdAt": "2026-11-10T14:57:46Z",
      "closedAt": "2026-11-11T18:29:41Z",
      "labels": [],
      "author": {
        "login": "Lean-Duong",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\r\n\r\nAvatar của liên hệ/nhóm trong danh sách hội thoại (sidebar trái) hiển thị bị **phóng to quá mức và cắt xén nội dung**: chỉ thấy phần giữa ảnh, phần xung quanh (mặt, logo, chữ, hoạ tiết) bị cắt mất.\r\n\r\n- Không xảy ra với tất cả avatar. Chủ yếu là **avatar mặc định của Zalo gốc**; đôi khi ảnh do người dùng tự tải lên cũng bị.\r\n- Hậu quả: không nhìn/nhận diện nhanh được nhóm của mình, danh sách hội thoại dài càng khó phân biệt.\r\n\r\nKỳ vọng: avatar hiển thị đủ nội dung và đúng tỉ lệ như Zalo PC / Zalo điện thoại, không bị zoom/cắt quá mức.\r\n\r\n### Reproduction\r\n\r\n1. Mở ctdozlite (GUI)"
    },
    {
      "number": 130,
      "title": "feat(auth): xác nhận trước khi đăng xuất và đăng nhập nhanh bằng tài khoản đã lưu (kiểu Facebook)",
      "state": "CLOSED",
      "createdAt": "2026-11-10T14:46:12Z",
      "closedAt": "2026-11-11T18:29:44Z",
      "labels": [],
      "author": {
        "login": "Lean-Duong",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nHai vấn đề nằm cùng luồng đăng xuất / đăng nhập, nên gộp chung một issue:\n\n1. **Đăng xuất không có bước xác nhận.** Trong Cài đặt và menu hồ sơ, nút \"Đăng xuất tài khoản\" thực hiện ngay khi bấm một lần — cả 3 điểm vào đều đặt `do_logout = true` rồi gửi `WorkerCmd::Logout` luôn. Với trackpad hoặc màn hình cảm ứng, một cú chạm nhầm là phiên bị xoá ngay và phải quét lại mã QR.\n2. **Chưa có danh sách tài khoản đã lưu + đăng nhập nhanh.** Multi-account đã có sẵn (`accounts/<uin>.json`, `WorkerCmd::SwitchAccount` chuyển tài khoản **không cần QR**), nhưng danh sách này chỉ xuất hiện tron"
    },
    {
      "number": 128,
      "title": "bug: lỗi hiển thị và đồng bộ",
      "state": "CLOSED",
      "createdAt": "2026-11-09T06:35:24Z",
      "closedAt": "2026-11-11T18:29:47Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Dragon-pixel-archive",
        "name": "",
        "is_bot": false
      },
      "body": "\n## Môi trường\n- **Hệ điều hành:** Windows 10\n- **Phiên bản `ctdozlite`:** v0.1.0\n- **Chế độ chạy:** app\n\n## Các bước tái hiện\n1. đăng nhập tài khoản\n2. mở cloud cá nhân\n3. mở tường nhà và nhật kí bạn bè\n4. chọn đồng bộ tin nhắn\n5. gửi tin nhắn từ tài khoản khác và thu hồi\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** \n- could cá nhân ko hiện tin nhắn văn bản, chỉ hiện thời gian\n- tường nhà và nhật kí bạn bè không hiện ảnh, chỉ hiện các skeleton, nếu mở link ảnh bằng trình duyệt ngoài thì vẫn thấy đc ảnh bth\n- đồng bộ tin nhắn không thành công\n- hiện rất nhiều event thu hồi tin nhắn từ người "
    },
    {
      "number": 126,
      "title": "Preserve placeholder-like contact aliases across offline restarts",
      "state": "CLOSED",
      "createdAt": "2026-11-09T03:15:36Z",
      "closedAt": "2026-11-11T18:29:50Z",
      "labels": [],
      "author": {
        "login": "coderabbitai[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "## Summary\n\nContact aliases that resemble generated placeholders, such as `123` or `Nhóm học`, may not replace an older thread name in SQLite. If the thread cache is unavailable during an offline restart, the older name can be displayed.\n\n## Required change\n\nUpdate the thread persistence path in `src/store.rs` and related contact-name handling in `src/chat.rs` so that persistence can distinguish contact aliases from generated placeholders. Preserve the safeguard that prevents generated placeholders from overwriting stored names.\n\n## Acceptance criteria\n\n- Persist and restore numeric aliases an"
    },
    {
      "number": 123,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-08T10:23:35Z",
      "closedAt": "2026-11-08T17:12:20Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "ngthzuan",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"1069\" height=\"750\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/0622076e-0989-472c-ae3e-36d4f6ff17d2\" />\nBị như hình-=))\n"
    },
    {
      "number": 122,
      "title": "gửi lại thông báo cũ khi mở app",
      "state": "CLOSED",
      "createdAt": "2026-11-08T06:51:39Z",
      "closedAt": "2026-11-08T17:00:36Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 11 26h2\nLỗi gửi lại thông báo cũ khi mở lại app trên win.\nthông báo của tin nhắn đã đọc và cuộc gọi cũ cũng bị gửi lại"
    },
    {
      "number": 120,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-08T02:04:45Z",
      "closedAt": "2026-11-08T17:07:41Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "bao2222-hub",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành: Windows 11 26H2 Insider Preview (26340.9843)\n- **Phiên bản `ctdozlite`:** v 0.0.9 Latest\n- **Chế độ chạy:** GUI (`--gui`) \n\n## Các bước tái hiện\n1. nhấn vào đồng bộ tin nhắn trên điện thoại trên ctdozlite\n2. điện thoại nhận được yêu cầu đồng bộ tin nhắn\n3. app Zalo trên điện thoại crash ngay khi nhấn \"đồng bộ ngay\"\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Ctdozlite treo hoặc không đồng bộ được tin nhắn\n- **Kỳ vọng:** đồng bộ được tin nhắn\n\n## Log (`--dev`)\ntreo ở khi nhấn \"đồng bộ tin nhắn) ```text\n  data decrypted (2706 bytes)\n→ GET https://p5-ctl-chat.za"
    },
    {
      "number": 119,
      "title": "Lỗi đã đọc tin nhắn rồi nhưng vẫn còn báo chưa đọc",
      "state": "CLOSED",
      "createdAt": "2026-11-08T00:08:19Z",
      "closedAt": "2026-11-08T12:41:39Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"122\" height=\"789\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/080cae27-8a60-48ac-9efe-445da72b3c58\" /> đã đọc tin nhưng khi mở app vô lại các dấu chọn báo tin nhắn không biến mất mà vẫn hiện như cũ\n"
    },
    {
      "number": 118,
      "title": "lỗi không hiển thị ảnh mà hiện link trong tin nhắn gửi",
      "state": "CLOSED",
      "createdAt": "2026-11-08T00:06:46Z",
      "closedAt": "2026-11-08T13:04:56Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"691\" height=\"367\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/13be682e-d722-4d09-811c-1f02e487e69d\" />\nlỗi không hiển thị ảnh mà hiện link trong tin nhắn gửi"
    },
    {
      "number": 117,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-08T00:04:30Z",
      "closedAt": "2026-11-08T00:07:25Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 26h2 win 11\nbug tin nhắn đọc rồi nhưng khi vào lại vẫn hiện số đỏ bên phải hộp tin nhắn \nCác tin nhắn group đọc hết vẫn hiện số đỏ báo tin nhắn mới kế bên như cũ gây nhầm lẫn cho người sử dụng"
    },
    {
      "number": 116,
      "title": "bug: Đồng bộ tin nhắn điện thoại thất bại do đường dẫn WASM bị hardcode trong sync_v2_helper.js",
      "state": "CLOSED",
      "createdAt": "2026-11-07T08:14:13Z",
      "closedAt": "2026-11-08T13:05:00Z",
      "labels": [],
      "author": {
        "login": "nguyenvanhuy0612",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 (x86_64)\n- **Phiên bản `ctdozlite`:** v0.0.8 (bản portable phát hành sẵn)\n- **Chế độ chạy:** GUI (`--gui --dev`)\n- **Môi trường phụ trợ:** Node.js v26.13.0\n\n## Tóm tắt lỗi\nKhi thực hiện tính năng \"Đồng bộ tin nhắn từ điện thoại ngay\" (`WorkerCmd::SyncPhoneMessages`), điện thoại có nhận được thông báo và người dùng đã bấm xác nhận đồng bộ, tuy nhiên phía client PC không thể giải mã và không kéo được tin nhắn về `zalo_history.db`.\n\nKhi kiểm tra luồng xử lý, `src/history_sync.rs` gọi lệnh `node sync_v2_helper.js gen-keys` để sinh cặp khóa Curve25519 ch"
    },
    {
      "number": 115,
      "title": "bug: TUI trên ubuntu server 22.04.5 LTS không đồng bộ được danh sách tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-11-07T03:00:19Z",
      "closedAt": "2026-11-11T18:29:53Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "lttkiet",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Ubuntu server 24.04.5 LTS headless\n- **Phiên bản `ctdozlite`:** v0.0.8\n- **Chế độ chạy:** TUI\n\n## Các bước tái hiện\n1. Chạy ctdozlite TUI `ctdozlite --tui --qr`\n2. Đăng nhập qua qr, xác nhận đăng nhập\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** App báo đăng nhập thành công, giao diện chính hiện lên nhưng không có tin nhắn, không có danh sách tin nhắn.\n- **Kỳ vọng:** App tải được danh sách tin nhắn và nội dung tin nhắn\n\n## Log (`--dev`)\nChạy lại với `ctdozlite --gui --dev` và dán đoạn log liên quan tại đây (nhớ xoá thông tin nhạy cảm / cookie nếu có):\n```tex"
    },
    {
      "number": 112,
      "title": "bug: Gõ tiếng việt trên debian 13 kde wayland",
      "state": "CLOSED",
      "createdAt": "2026-11-06T14:50:49Z",
      "closedAt": "2026-11-11T18:29:56Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "timaivn",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** : Debian 13 Trixie Wayland\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-port`)\n\n## Các bước tái hiện\n1. Không gõ"
    },
    {
      "number": 111,
      "title": "bug: Link không xuất hiện trong tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-11-06T06:35:04Z",
      "closedAt": "2026-11-08T13:04:53Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "fouze555",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 24H2 LTSC\n- **Phiên bản `ctdozlite`:** v0.07\n- **Chế độ chạy:** GUI (`--gui`) \n\n## Các bước tái hiện\n1. Gửi đường link một trang web bất kỳ\n2. Zalo tự tạo thumbnail cho đường link\n3. Chỉ hiện lên và mở được thumbnail như ảnh chứ không thấy được đường link\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Chỉ thấy được thumbnail và mở lên như ảnh\n- **Kỳ vọng:** Thấy được đường link và có thể click vào\n\n\n"
    },
    {
      "number": 110,
      "title": "feat(<scope>): <summary>Thêm mã khoá Zalo để mục đích riêng tư hơn (có thể 4 chữ số hoặc custom lên)",
      "state": "CLOSED",
      "createdAt": "2026-11-06T03:51:30Z",
      "closedAt": "2026-11-27T14:24:31Z",
      "labels": [],
      "author": {
        "login": "LKW1989-kw",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nTrong zalo PC có 1 chức năng về privacy khoá zalo bằng mặt mã 4 số và shortcut Ctrl + L để khoá nhanh zalo và nhập mk 4 số dc cài sẵn để truy cập vào zalo \n\n### Proposal\n\n.\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 109,
      "title": "bug: tin nhắn người khác gửi chữ bị giật",
      "state": "CLOSED",
      "createdAt": "2026-11-06T00:24:26Z",
      "closedAt": "2026-11-15T18:11:06Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "win 11 26h2 \nv0.0.8\nMở app lên thì một số chữ trong chat cá nhân bị giật khung hình nhòe chữ\n"
    },
    {
      "number": 108,
      "title": "bug: Không đồng bộ đc tin nhăn ở phiên bản mới nhất",
      "state": "CLOSED",
      "createdAt": "2026-11-05T15:06:44Z",
      "closedAt": "2026-11-08T17:07:45Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "clockertron",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n-Hệ điều hành: Windows 10 IoT Enterprise LTSC 2021\n-Phiên bản `ctdozlite`: 0.0.8\n-Chế độ chạy GUI\n\n## Các bước tái hiện\n1. Bấm đồng bộ trong zlite\n2. Điện thoại báo về \n3. Bấm đồng bộ mà bên PC thì ko có đồng bộ dcd\n"
    },
    {
      "number": 107,
      "title": "bug: Không mở/xem được link trên Windows 10",
      "state": "CLOSED",
      "createdAt": "2026-11-05T13:07:52Z",
      "closedAt": "2026-11-11T18:29:58Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "SanRocKk2005",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Tôi đã kiểm tra danh sách tính năng và lỗi đã biết.\n\n## Môi trường\n- **Hệ điều hành:** Windows 10\n- **Phiên bản `ctdozlite`:** 0.0.8\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Mở ứng dụng `ctdozlite` trên Windows 10.\n2. Gửi một đường dẫn (link) trong cửa sổ hội thoại.\n3. Nhấp vào đường dẫn đã gửi để mở hoặc xem.\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Nhấp vào link không có phản hồi, link không thể xem/mở được trong trình duyệt.\n- **Kỳ vọng:** Khi bấm vào link, ứng dụng sẽ mở liên kết đó bằng trình duyệt mặc định trên Windows.\n\n## Log (`--dev`)\nC"
    },
    {
      "number": 103,
      "title": "bug: Lỗi đa tài khoản",
      "state": "CLOSED",
      "createdAt": "2026-11-05T03:54:20Z",
      "closedAt": "2026-11-11T18:30:06Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "vietsonbui",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:**Windows 11 26H2\n- **Phiên bản `ctdozlite`:** 0.0.8\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. Cài đặt\n2. Tài khoản\n3. Đa tài khoản\n4. Không thêm tài khoản\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:**  Dừng ở màn hình thêm tài khoản, không thể "
    },
    {
      "number": 102,
      "title": "bug: Không xem video được trực tiếp trong tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-11-05T03:01:04Z",
      "closedAt": "2026-11-11T18:30:09Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "UhhhhOkayyyy",
        "name": "",
        "is_bot": false
      },
      "body": "\n## Môi trường\n- **Hệ điều hành:** Windows 10 \n- **Phiên bản `ctdozlite`:** ctdozlite-0.0.8-setup-windows-x86_64.exe\n\n\nHi ad, mình thấy người khác gởi video nhưng mình ko bấm xem được, bấm nó tải file về máy tính nhưng cũng ko mở thư mục chứa file nên mình mất công tìm kiếm nữa. Nhờ bạn fix với ạ. Cảm ơn bạn. \n<img width=\"634\" height=\"1025\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/916fdb2f-49e9-4eb9-93f3-cea479d25735\" />\n\nKhi tải xong file bị mã hóa cũng ko mở được ạ\n\n<img width=\"905\" height=\"312\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/787c52d0-6a79-4356"
    },
    {
      "number": 101,
      "title": "Bug: Không gõ được tiếng Việt",
      "state": "CLOSED",
      "createdAt": "2026-11-05T02:41:10Z",
      "closedAt": "2026-11-11T18:30:12Z",
      "labels": [],
      "author": {
        "login": "baodinhgia2011github",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nKhi sử dụng Zalo Rust GUI, không thể trò chuyện qua thanh chat hoặc tìm kiếm tên người dùng bằng tiếng Việt\n\n### Reproduction\n\n1. Mở ctdozlite\n2. Chạy Unikey bằng fcitx5\n3. Gõ trò chuyện vào thanh chat và tìm kiếm người dùng\n\n\n### Area\n\nauth\n\n### Server error_code (if any)\n\n_No response_\n\n### Environment\n\n- OS / Version: Arch Linux x86_64 6.18.55-1-lts\n- ctdozlite version: v0.0.8\n- Interface: GUI\n- Logs (redacted): None\n\n\n### Secret check\n\n- [x] I confirm no session tokens, cookies, IMEI, phone numbers or raw captures are included."
    },
    {
      "number": 100,
      "title": "bug: trên mac chip apple , lỗi không đồng bộ tin nhắn được",
      "state": "CLOSED",
      "createdAt": "2026-11-05T01:23:19Z",
      "closedAt": "2026-11-08T17:07:47Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "lebad280324",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 98,
      "title": "Lỗi hiện tại là không trả lời tin nhắn chỉ định , không thả hiệu ứng được cho tin nhắn , âm thanh thông báo của app vẫn chưa có và chưa thấy nổi thông báo mới khi người khác nhắn tin cần ưu tiên hoàn thiện các tính năng thông báo trước",
      "state": "CLOSED",
      "createdAt": "2026-11-04T18:26:59Z",
      "closedAt": "2026-11-07T19:06:15Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "phamducit2005-bot",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** GUI (`--gui`) / TUI (`--tui`) / Headless (`--mcp` hoặc `--api-"
    },
    {
      "number": 95,
      "title": "bug: Đồng bộ thành công nhưng không tải được nội dung tin nhắn (openSUSE)(GUI)",
      "state": "CLOSED",
      "createdAt": "2026-11-04T12:54:43Z",
      "closedAt": "2026-11-04T15:39:02Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "lttkiet",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** openSUSE Tumbleweed 20261102\n- **Phiên bản `ctdozlite`:** 0.0.7\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Các bước tái hiện\n1. Chạy ctdozlite\n2. Đăng nhập bằng mã QR\n3. Bấm đồng bộ tin nhắn tại màn hình chính hoặc qua tab đồng bộ trong menu cài đặt\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** App hiện thông báo đồng bộ thành công, lấy được danh sách nhóm và người đã có tin nhắn, nhưng không hiển thị nội dung tin nhắn. \n> [!NOTE]\n> App vẫn lấy được nội dung trong phần My Documents.\n- **Kỳ vọng:** App tải và hiển thị đầy đủ nội dung tin nhắn của các nhóm/cá nhân sa"
    },
    {
      "number": 94,
      "title": "bug: Không tạo được reminder hẹn giờ, không có âm thanh tin nhắn mới, không thả icon được, không sync tin nhắn được",
      "state": "CLOSED",
      "createdAt": "2026-11-04T09:40:43Z",
      "closedAt": "2026-11-07T19:06:17Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "UhhhhOkayyyy",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:**  macos 26.7 + Windows 10 \n- **Phiên bản `ctdozlite`:** ctdozlite-0.0.7 \n\nHi bạn, Cảm ơn bạn đã tạo app này, rất hữu ích cho mình cần đăng nhập zalo trên nhiều máy tính. \n\nMình muốn báo 1 vài lỗi là:\n- mình không bấm chuột phải vào tin nhắn để tạo re"
    },
    {
      "number": 91,
      "title": "bug: Changing the languages the saved download file address problem and the sync message future doesn't seems to work",
      "state": "CLOSED",
      "createdAt": "2026-11-04T06:31:12Z",
      "closedAt": "2026-11-08T17:07:50Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Lexus101987",
        "name": "",
        "is_bot": false
      },
      "body": "change the languages the saved download address is try to choose a file instead of a folder and although I selected english it still in the vietnamese interface without any button to make the change however the setting still remain in english even after restart and well the message sync future doesn't work at all although some new message of today still recived but the old messages on my personal phone don't And beside that hope you also reduce the annoying amount of notifications that show up in use. Thank you for hearing us."
    },
    {
      "number": 89,
      "title": "bug: tag tên người sử dụng @ không hoạt động",
      "state": "CLOSED",
      "createdAt": "2026-11-04T04:23:46Z",
      "closedAt": "2026-11-06T16:04:47Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** Windows 11 23H2\n- **Phiên bản `ctdozlite`:** v0.0.7\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. mở app\n2. vào một group bất kỳ\n3. nhấn @ để kiểm tra, list tên người không hiện ra, cũng không có đề xuất người trong group\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Không sử dụng được tag @name\n- **Kỳ vọng:** Sử dụng được\n\n## Log (`--dev`)\nChạy lại với `ctdozlite --gui --dev` và dán đoạn log liên quan tại đây (nhớ xoá thông tin nhạy cảm / cookie nếu có):\n```text\n\n```\n"
    },
    {
      "number": 88,
      "title": "feat(<scope>): <summary>Cho phép đổi font chữ của giao diện",
      "state": "CLOSED",
      "createdAt": "2026-11-04T04:21:04Z",
      "closedAt": "2026-11-11T18:30:15Z",
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\ngiao diện hiện tại không thể đổi được font chữ trên windows 64\n\n### Proposal\n\nĐiều chỉnh trong setting của app thay vì sửa đổi json\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 87,
      "title": "bug: Lỗi đồng bộ tin nhắn, đồng bộ trạng thái GHIM TIN NHẮN trên Zalo",
      "state": "CLOSED",
      "createdAt": "2026-11-04T04:20:09Z",
      "closedAt": "2026-11-08T17:07:53Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "ubuntu2310fake",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Fedora Linux 44\n- **Phiên bản `ctdozlite`:** Native 0.0.7\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. Đăng nhập Zalo\n2. Chọn đồng bộ tin nhắn\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Không hiện yêu cầu đồng bộ lên điện thoại, và tin nhắn k"
    },
    {
      "number": 86,
      "title": "bug: Lỗi ko có icon dưới thanh dock trong ubuntu 26.04, ko đồng bộ đc tin nhắn vs điện thoại. Ko tương thích với bộ gõ ngó sen (gõ bị mất chữ tiếng Việt",
      "state": "CLOSED",
      "createdAt": "2026-11-04T03:18:28Z",
      "closedAt": "2026-11-08T17:07:56Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "toilinh237",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Ubuntu 26.04 Gnome 50\n- **Phiên bản `ctdozlite`: Native v0.0.7\n- **Chế độ chạy:** GUI \n"
    },
    {
      "number": 84,
      "title": "feat(<scope>): <summary> Nên thêm nút Auto-Scroll button để xuống tin nhắn mới nhất, và hay bị flick khi ấn vào cuộc hội thoại có tin nhắn mới",
      "state": "CLOSED",
      "createdAt": "2026-11-04T02:59:29Z",
      "closedAt": "2026-11-04T15:53:31Z",
      "labels": [],
      "author": {
        "login": "tinzisreal",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n<img width=\"1497\" height=\"903\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/63302807-377a-4058-b074-148e647579b6\" />\n\n### Proposal\n\nNên thêm nút Auto-Scroll button để xuống tin nhắn mới nhất, và hay bị flick khi ấn vào cuộc hội thoại có tin nhắn mới\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 83,
      "title": "[Feature Request] Support importing chat history from the official Zalo PC client",
      "state": "CLOSED",
      "createdAt": "2026-11-03T22:56:10Z",
      "closedAt": "2026-11-15T18:11:08Z",
      "labels": [],
      "author": {
        "login": "Subgeneric",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nI'm trying to switch from the official Zalo PC client to ctdozlite, but I don't want to lose my existing chat history. Although ctdozlite supports importing certain database and JSON formats, support for the official Zalo PC client's native data or backup format isn't clear such as zl.zip files.\n\n\n### Proposal\n\nPlease add support for importing chat history directly from the official Zalo PC client, including:\n\n- Detecting or selecting the official Zalo PC data folder.\n- Reading and decoding its native database or backup format.\n- Preserving messages, timestamps, sender information"
    },
    {
      "number": 82,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-03T14:04:52Z",
      "closedAt": "2026-11-03T14:09:34Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "NahXD",
        "name": "",
        "is_bot": false
      },
      "body": "\n## Môi trường\n- **Hệ điều hành:** Windows 11 Pro 26H2\n- **Phiên bản `ctdozlite`:** 0.07\n- **Chế độ chạy:** GUI \n\n## Các bước tái hiện\n1. Chat bình thường trên điện thoại\n2. mở hộp thoại của người mình vưa nhắn\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** Bị lỗi phải tắt đi mở lại mới thấy tin mà tin nhắn bị lỗi ko đọc được\n- **Kỳ vọng:** tin nhắn sync tự điện thoại sang pc nhanh chóng, nhắn tiếng việt có dấu bình thường\n\n<img width=\"1039\" height=\"717\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/fd12d492-ea84-4b7c-81f9-da0c0359b293\" />\n\n\n## Log (`--dev`)\n→ GET https://wpa.zal"
    },
    {
      "number": 81,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-03T12:11:58Z",
      "closedAt": "2026-11-11T18:30:18Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "Saphira8585",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Arch Linux (ví dụ: Windows 11 23H2 / macOS 15.2 Apple Silicon / Ubuntu 24.04)\n- **Phiên bản `ctdozlite`:v0.0.7 Native ** (xem góc trên bên trái cửa sổ ứng dụng hoặc chạy `ctdozlite --version`)\n- **Chế độ chạy:** Run the Appimage file\n\n## Các bước tá"
    },
    {
      "number": 80,
      "title": "mình thấy nên thêm tính năng lưu acc chứ mỗi lần đăng nhập vào phải quét lại mã nó mất khá nhiều tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-11-03T11:25:46Z",
      "closedAt": "2026-11-11T18:30:22Z",
      "labels": [],
      "author": {
        "login": "phamducit2005-bot",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\ngóp ý\n\n### Proposal\n\nmình thấy nên thêm tính năng lưu acc chứ mỗi lần đăng nhập vào phải quét lại mã nó mất khá nhiều tin nhắn\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 79,
      "title": "feat: chống thu hồi tin nhắn, chuyển tiếp media, gửi ảnh gốc HD, chụp màn hình và hiển thị đang soạn thảo / đã xem",
      "state": "CLOSED",
      "createdAt": "2026-11-03T10:32:29Z",
      "closedAt": "2026-11-06T16:03:05Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nNhằm nâng cao trải nghiệm nhắn tin hàng ngày trên `ctdozlite` tương đương hoặc vượt trội so với Zalo PC chính thức, nhóm tính năng tương tác hội thoại cốt lõi sau đã được bổ sung & hoàn thiện:\n\n1. **Chống xoá / xem lại tin nhắn đã bị thu hồi (Anti-Recall)**: Giữ lại toàn bộ văn bản và media/ảnh/sticker của tin nhắn thay vì xoá trắng thành `[Tin nhắn đã thu hồi]`.\n2. **Chuyển tiếp tin nhắn (Forward Message)**: Hỗ trợ chuyển tiếp mượt mà cả Text, Sticker và Hình ảnh (tự động nhận diện CDN Zalo để tải về và forward đính kèm).\n3. **Gửi ảnh gốc HD (Original Quality)**: Thêm nút chuyển "
    },
    {
      "number": 77,
      "title": "bug(gui): avatar nhóm bị sai tỷ lệ hình học (phình to lòi góc) và méo aspect ratio",
      "state": "CLOSED",
      "createdAt": "2026-11-03T07:24:36Z",
      "closedAt": "2026-11-06T16:03:03Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nAvatar nhóm (cả avatar tổng hợp `zavatar-multi` và ảnh đại diện nhóm tùy chỉnh) hiện đang gặp các vấn đề nghiêm trọng về mặt hình học và tỷ lệ hiển thị (aspect ratio):\n\n1. **Avatar nhóm tổng hợp (`zavatar-multi` / `multi:`) bị phình to và lồi 4 góc ra ngoài**:\n   - Trong `src/gui/theme.rs`, toạ độ của các avatar con 4 góc được tính bằng `center ± (radius - sub_r)`.\n   - Khoảng cách từ tâm đến các góc là $d = \\sqrt{2} \\cdot (R - r)$.\n   - Với $r = 0.52 R$, điểm xa nhất của avatar con đạt tới $d + r = \\sqrt{2}(0.48 R) + 0.52 R \\approx 1.20 R$.\n   - **Hậu quả**: Bốn góc của avatar nh"
    },
    {
      "number": 76,
      "title": "feat(group): hiển thị avatar người gửi, danh sách thành viên nhóm và highlight @mention",
      "state": "CLOSED",
      "createdAt": "2026-11-03T07:11:36Z",
      "closedAt": "2026-11-06T16:03:02Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nTrải nghiệm trò chuyện nhóm (Group Chat) trong ctdozlite hiện còn thiếu một số thành phần quan trọng so with Zalo PC chuẩn:\n\n1. **Avatar người gửi trong nhóm chat**: Các tin nhắn đến từ thành viên nhóm hiện chỉ hiển thị chữ cái đầu trên nền màu (fallback), chưa hiển thị ảnh đại diện thật của từng người gửi (do `avatar_by_name` hiện tại chỉ lấy từ danh bạ chat 1-1 `threads.filter(|th| !th.is_group)`, chưa lấy từ danh sách thành viên của nhóm).\n2. **Không xem được danh sách thành viên nhóm**: Khi ở trong nhóm chat, Info Drawer bên phải và Header chưa có mục xem danh sách thành viên "
    },
    {
      "number": 75,
      "title": "bug(chat): gửi tập tin đính kèm (PDF, DOCX, ZIP...) thất bại với HTTP 405 do asyncfile/msg thiếu fileUrl từ WebSocket file_done",
      "state": "CLOSED",
      "createdAt": "2026-11-03T06:25:33Z",
      "closedAt": "2026-11-04T15:31:40Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n\n• Phiên bản: `v0.0.6` & `v0.0.7`\n• Hệ điều hành: macOS / Linux / Windows\n• Tính năng: Gửi tập tin đính kèm (File / Document: `.pdf`, `.docx`, `.xlsx`, `.zip`, `.txt`...) & Video trong hội thoại cá nhân và nhóm.\n\n---\n\n## Mô tả lỗi & Các bước tái hiện\n\n1. Mở bất kỳ hội thoại nào (cá nhân, nhóm hoặc Cloud của tôi).\n2. Bấm vào biểu tượng kẹp ghim (Gửi File / Video) và chọn một tập tin tài liệu (ví dụ: `file_test.pdf` hoặc `.docx`).\n3. **Thực tế:** Ứng dụng báo lỗi đỏ:\n   `Lỗi gửi 'file_test.pdf': HTTP 405 Method Not Allowed from https://tt-files-wpa.zaloapp.com/api/message/sharefile"
    },
    {
      "number": 74,
      "title": "bug: Lưu file file bị đổi tên",
      "state": "CLOSED",
      "createdAt": "2026-11-03T03:47:23Z",
      "closedAt": "2026-11-03T05:45:23Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "amm119",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** macOS 26.5.2 Apple Silicon\n- **Phiên bản `ctdozlite`:** 0.0.6\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\nNhận file từ người dùng khác lưu về (tôi gặp vấn đề với file .doc\n\n## Kết quả thực tế vs. kỳ vọng\n- **Thực tế:** renewMedia.doc\n- **Kỳ vọng:**"
    },
    {
      "number": 73,
      "title": "bug: Lỗi đồng bộ tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-11-03T03:34:58Z",
      "closedAt": "2026-11-03T05:45:21Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "nguyenphuong10102003",
        "name": "",
        "is_bot": false
      },
      "body": "Tôi đăng nhập nhưng tin nhắn không có đồng bộ lên app và app ko gửi lệnh đồng bộ lên app zalo trên đt"
    },
    {
      "number": 72,
      "title": "feat(gui): cải thiện hiển thị ảnh trong chat (tăng kích thước, ẩn raw link, thêm trình xem ảnh in-app)",
      "state": "CLOSED",
      "createdAt": "2026-11-03T03:25:34Z",
      "closedAt": "2026-11-03T05:45:19Z",
      "labels": [],
      "author": {
        "login": "slothteabar",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nTrên bản Windows 11 (Native v0.0.6), tin nhắn hình ảnh trong khung chat hiện tại đang hiển thị giống dạng thẻ link preview hơn là tin nhắn media chuẩn, gây bất tiện khi theo dõi:\n1. Kích thước ảnh thu nhỏ (thumbnail) quá bé.\n2. Hiển thị thừa phần text đường dẫn CDN (`photo-stal-...zdn.vn/...`) và tên miền ở ngay dưới bức ảnh, gây rối mắt.\n3. Khi click vào ảnh thì bị đẩy ra trình duyệt web bên ngoài thay vì xem trực tiếp được trong ứng dụng.\n\n<img width=\"294\" height=\"239\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/73a7f8aa-6dca-40de-9f3c-d6a2be17b24a\" />\n\n<img widt"
    },
    {
      "number": 71,
      "title": "bug(gui): lỗi nuốt dấu cách / dính chữ khi gõ bộ gõ tiếng Việt Telex mặc định trên macOS",
      "state": "CLOSED",
      "createdAt": "2026-11-03T02:49:51Z",
      "closedAt": "2026-11-03T05:45:16Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## Môi trường\n- **Hệ điều hành:** macOS (Apple Silicon M-series & Intel, macOS 14 Sonoma / macOS 15 Sequoia)\n- **Bộ gõ:** Bộ gõ tiếng Việt mặc định của macOS (Vietnamese Simple Telex / Telex)\n- **Phiên bản `ctdozlite`:** v0.0.6\n- **Chế độ chạy:** GUI (`--gui`)\n\n## Mô tả lỗi & Các bước tái hiện\n1. Mở `ctdozlite` trên macOS và chọn bộ gõ tiếng Việt mặc định của hệ điều hành.\n2. Tại ô nhập tin nhắn (hoặc ô tìm kiếm), gõ một câu tiếng Việt bình thường (ví dụ: `xin chào các bạn`).\n3. **Thực tế:** Các từ bị dính liền vào nhau thành `xinchàocácbạn` (hoặc phải bấm phím Space 2 lần liên tiếp thì mới có"
    },
    {
      "number": 68,
      "title": "feat: thêm tính năng đồng bộ tin nhắn từ điện thoại",
      "state": "CLOSED",
      "createdAt": "2026-11-02T09:31:12Z",
      "closedAt": "2026-11-02T14:06:16Z",
      "labels": [],
      "author": {
        "login": "Zqw1k",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nhiện tại project chỉ đồng bộ từ cloud, không có chức năng sync từ điện thoại như web/pc\n\n### Proposal\n\nthêm tính năng đồng bộ từ điện thoại\n\n### Evidence\n\n\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 67,
      "title": "fix(notifications): mute/unmute state does not sync with official Zalo PC",
      "state": "CLOSED",
      "createdAt": "2026-11-02T06:48:59Z",
      "closedAt": "2026-11-02T14:06:13Z",
      "labels": [],
      "author": {
        "login": "Harry-Huy",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nActual: Notification mute/unmute state is not synchronized between ctdozlite and official Zalo PC.\n\nExpected: Both clients should reflect the same notification mute/unmute state for the same conversation.\n\nThe affected direction(s), timing, and behavior after restarting have not been confirmed.\n\n### Reproduction\n\n1. Sign in to the same Zalo account in ctdozlite and official Zalo PC.\n2. Change a conversation's notification setting (mute/unmute) in one client.\n3. Check the same conversation's notification state in the other client.\n\nReported result: the states do not synchronize. Th"
    },
    {
      "number": 66,
      "title": "bug:",
      "state": "CLOSED",
      "createdAt": "2026-11-02T06:31:52Z",
      "closedAt": "2026-11-02T06:44:58Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "dangvusns",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 23H2\n- **Phiên bản `ctdozlite`:** Native 0.0.5\n- **Chế độ chạy:** GUI trên Windows\n\nHiện tại mình không gõ tiếng Việt được, mình đang sử dụng Unikey\n"
    },
    {
      "number": 64,
      "title": "feat(<scope>): <summary>Mong team thêm proxy vào để sử dụng được nhiều Zalo trên PC",
      "state": "CLOSED",
      "createdAt": "2026-11-02T05:10:10Z",
      "closedAt": "2026-11-02T14:06:18Z",
      "labels": [],
      "author": {
        "login": "lhbkhanh801-a11y",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nMong team thêm proxy vào để sử dụng được nhiều Zalo trên PC\n\n### Proposal\n\nMong team thêm proxy vào để sử dụng được nhiều Zalo trên PC\n\n### Evidence\n\n- Evidence / capture:\n- Observed error_code:\n\n\n### Context\n\n- ADR / RFC: None\n- Alternatives considered:\n"
    },
    {
      "number": 63,
      "title": "bug: lỗi khi tên zalo trùng nhau",
      "state": "CLOSED",
      "createdAt": "2026-11-02T02:19:49Z",
      "closedAt": "2026-11-02T03:06:48Z",
      "labels": [
        {
          "name": "bug",
          "color": "d73a4a"
        }
      ],
      "author": {
        "login": "buildertv",
        "name": "",
        "is_bot": false
      },
      "body": "> **Trước khi mở issue:** Vui lòng kiểm tra bảng **[Tính năng & giới hạn (`docs/TINH_NANG.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/TINH_NANG.md)** và **[Lỗi đã biết (`docs/DA_BIET.md`)](https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/DA_BIET.md)** để xem vấn đề đã được ghi nhận chưa.\n\n## Môi trường\n- **Hệ điều hành:** Windows 11 25H2\n- **Phiên bản `ctdozlite`:** 0.0.4\n- **Chế độ chạy:** GUI\n\n## Các bước tái hiện\n1. ấn vào tên 1 người vừa nhận tin nhắn\n2. tự động nhảy ra 1 cửa số chat của người khác trùng tên\n\n```\n\n\n"
    },
    {
      "number": 58,
      "title": "bug(windows): Microsoft Defender flags ctdozlite-0.0.3-setup-windows-x86_64.exe as Trojan (Severe) and removes it",
      "state": "CLOSED",
      "createdAt": "2026-11-01T17:57:59Z",
      "closedAt": "2026-11-01T19:07:22Z",
      "labels": [],
      "author": {
        "login": "thedtvn",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nRight after downloading the Windows setup installer from the official v0.0.3 GitHub release, Microsoft Defender (Windows Security) blocked and removed it as a **Severe Trojan**. The installer never ran.\n\n**Defender alert details**\n\n| Field | Value |\n|---|---|\n| Alert level | Severe |\n| Status | Removed |\n| Date | 02/11/2026 00:51 (UTC+7) |\n| Category | Trojan |\n| Details | \"This program is dangerous and executes commands from an attacker.\" |\n| Affected file | `C:\\Users\\<user>\\Downloads\\ctdozlite-0.0.3-setup-windows-x86_64.exe` |\n| Webfile | `https://release-assets.githubuserconten"
    },
    {
      "number": 56,
      "title": "app chiếm quá nhiều ram trong windows server 2019",
      "state": "CLOSED",
      "createdAt": "2026-11-01T15:42:01Z",
      "closedAt": "2026-11-01T15:46:32Z",
      "labels": [],
      "author": {
        "login": "heroes1412",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\n<img width=\"633\" height=\"235\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/4bff49cd-0448-41ea-ba76-7a9090e826e8\" />\nmình là ng dùng bình thường, k phải marketing hay gì mà nhiều group nhưng v0.0.2 thấy chiếm 400mb ram, 0.0.3 chiếm 2gb luôn\n\n### Reproduction\n\n1.\n2.\n3.\n\n\n### Area\n\nauth\n\n### Server error_code (if any)\n\n_No response_\n\n### Environment\n\n- OS / Version:\n- ctdozlite version:\n- Interface: GUI / TUI\n- Logs (redacted):\n\n\n### Secret check\n\n- [x] I confirm no session tokens, cookies, IMEI, phone numbers or raw captures are included."
    },
    {
      "number": 38,
      "title": "feat(<scope>): <summary> Hẹn giờ gửi tin nhắn (Schedule message)",
      "state": "CLOSED",
      "createdAt": "2026-11-01T11:16:06Z",
      "closedAt": "2026-11-01T19:07:24Z",
      "labels": [],
      "author": {
        "login": "vuduc810",
        "name": "",
        "is_bot": false
      },
      "body": "### Summary\n\nỨng dụng hiện tại chưa hỗ trợ lập lịch gửi tin nhắn vào một thời điểm cụ thể trong tương lai. \n\nTính năng này giúp người dùng chủ động gửi tin nhắn công việc, đặt lịch nhắc nhở hoặc nhắn tin ngoài giờ làm việc mà không làm phiền người nhận ngay lập tức (tương tự như trải nghiệm hẹn giờ gửi trên app tin nhắn của Google trên Android).\n\n### Proposal\n\nThêm tính năng \"Hẹn giờ gửi tin nhắn\" (Schedule Send) tương tự app tin nhắn của Google trên Android:\n\n- Luồng thao tác: Nhấn giữ nút \"Gửi\" (hoặc qua một icon hẹn giờ cạnh khung nhập liệu) để mở menu chọn thời gian.\n- Tùy chọn thời gian: "
    },
    {
      "number": 35,
      "title": "Bổ sung REST API, MCP",
      "state": "CLOSED",
      "createdAt": "2026-11-01T10:48:21Z",
      "closedAt": "2026-11-01T19:07:26Z",
      "labels": [],
      "author": {
        "login": "congnvp",
        "name": "",
        "is_bot": false
      },
      "body": "Mình đang rất kỳ vọng dự án này có thể phát triển mở các tính năng tích hợp công cụ thứ ba vào để quản lý tin nhắn, trả lời tự động... Và có phương thức trả dữ liệu/đồng bộ dữ liệu cho công cụ thứ ba để dễ quản lý và lưu trữ. "
    },
    {
      "number": 34,
      "title": "Rủi ro pháp lý về thương hiệu & bản quyền từ VNG và đề xuất hướng khắc phục",
      "state": "CLOSED",
      "createdAt": "2026-11-01T09:46:02Z",
      "closedAt": "2026-11-01T19:07:29Z",
      "labels": [],
      "author": {
        "login": "OngAnBaNgan",
        "name": "",
        "is_bot": false
      },
      "body": "Chào tác giả và đội ngũ phát triển,\n\nTrước tiên, cảm ơn các bạn vì đã tạo ra một dự án mã nguồn mở rất thú vị và chất lượng bằng Rust. Tuy nhiên, với tư cách là một người quan tâm đến sự phát triển lâu dài của dự án, mình muốn đóng góp một vài ý kiến quan trọng liên quan đến **rủi ro pháp lý** từ phía VNG/Zalo. \n\nCác công ty công nghệ lớn như VNG thường có chính sách bảo vệ thương hiệu và Điều khoản sử dụng (ToS) rất khắt khe đối với các ứng dụng bên thứ ba (đặc biệt là hành vi reverse engineering API). Để tránh việc kho lưu trữ (repo) này bị report đánh gậy bản quyền (DMCA Takedown) hoặc tác "
    },
    {
      "number": 33,
      "title": "Lỗi phông chữ ở mục đăng nhập Zalo, không hiển thị trên tên/logo app ở chuyển tab",
      "state": "CLOSED",
      "createdAt": "2026-11-01T09:32:42Z",
      "closedAt": "2026-11-01T10:47:00Z",
      "labels": [],
      "author": {
        "login": "maiminhdung",
        "name": "",
        "is_bot": false
      },
      "body": "Thông tin hệ điều hàng:\n+ OS: Nobara Linux 44 (Fedora 44)\n+ DE: GNOME 50.6\n+ WM: Mutter (Wayland)\n\nLỗi xảy ra ở phiên bản 0.0.2 của app.\n\n<img width=\"1016\" height=\"703\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/98561c10-1a73-4453-bbb1-0a986c54223c\" />\n<img width=\"1016\" height=\"703\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/191c7fc3-aefa-4708-8437-ea7db3f3455a\" />"
    },
    {
      "number": 32,
      "title": "fix(ui): trạng thái online đang đặt cứng — mọi hội thoại 1-1 đều hiện chấm xanh",
      "state": "CLOSED",
      "createdAt": "2026-11-01T09:24:29Z",
      "closedAt": "2026-11-01T10:46:58Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Báo cáo gốc: #31 (mục 3, macOS, bản đầu): *\"Giao diện luôn hiển thị mặc định những người dùng là đang online dù không hề biết state online của người đó\"*.\n- Cùng triệu chứng xuất hiện trong ảnh của #8 (`Nhóm đang hoạt động`) và trong ảnh #31 (`Chưa kết bạn trên Zalo` vẫn có chấm xanh).\n\n## Current behaviour\nApp chưa từng gọi bất kỳ API/field presence nào — toàn bộ chỉ báo online là hằng số trong code giao diện:\n\n- `src/gui/workspace.rs:804` — mọi hội thoại không phải nhóm (`!t.is_group`) đều được vẽ chấm xanh trong danh sách chat.\n- `src/gui/workspace.rs:1493` — avatar ở khung cha"
    },
    {
      "number": 31,
      "title": "Issue trên MacOS version đầu",
      "state": "CLOSED",
      "createdAt": "2026-11-01T09:05:23Z",
      "closedAt": "2026-11-01T10:47:14Z",
      "labels": [],
      "author": {
        "login": "trungnt1000vn",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"1395\" height=\"760\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/0ed69a73-0fd5-456c-a9e1-12ca7c5112c2\" />\n\n<img width=\"1397\" height=\"791\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/0dbb06f0-3ff9-4e7c-9f35-9f28c91af493\" />\n\nList các vấn đề : \n- Danh sách chat đang bị sai, hiển thị sai cả về mặt thời gian, thứ tự \n- Chưa sync được lịch sử tin nhắn, hoàn toàn không có gì dù đã đồng ý chuyển tin nhắn sang.\n- Giao diện luôn hiển thị mặc định những người dùng là đang online dù không hề biết state online của người đó\n- Nhóm đang hiển thị ID của nhóm chứ chưa"
    },
    {
      "number": 27,
      "title": "task(net): try multiple host candidates per endpoint instead of one verified constant",
      "state": "CLOSED",
      "createdAt": "2026-11-01T07:44:25Z",
      "closedAt": "2026-11-01T19:07:31Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n\n- Parent: #3 (item 2 — domain 404)\n- Follows: #22 (Fix A: hằng số đã verify thắng `zpw_service_map_v3`)\n- Blocked by: None\n- Nhãn đề xuất: `tech-debt` (repo chưa có nhãn này; account mở issue không có quyền `push` để tạo nhãn upstream)\n\n## Scope\n\nFix A khiến mỗi endpoint chỉ còn **một** host đã verify. Đúng cho lỗi 404 hiện tại, nhưng đổi lại: khi Zalo xoay host đã verify (`tt-chat3` → `tt-chat4`, `p5-msg-chat` → `p6-…`), client bám hằng số cũ và 404 cho tới khi có bản build mới. Đợt này bỏ giả định \"một host đúng cho mỗi endpoint\":\n\n- Mỗi endpoint giữ **danh sách candidate** theo "
    },
    {
      "number": 24,
      "title": "Lỗi (windows) và đề xuất tính năng",
      "state": "CLOSED",
      "createdAt": "2026-11-01T07:15:42Z",
      "closedAt": "2026-11-01T19:07:34Z",
      "labels": [],
      "author": {
        "login": "DEWE-ex",
        "name": "",
        "is_bot": false
      },
      "body": "Lỗi:\n\n<img width=\"1026\" height=\"66\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/26c6025b-13da-44a9-b5e7-e488d7165acd\" />\n- Phần border khi thu nhỏ cửa sổ/upfile bị lỗi\n- Không có tin nhắn group\n- Files từ điện thoại lên pc bị chuyển thành link (từ laptop về điện thoại bình thường)\nĐề xuất tính năng (về cơ bản là mấy cái tính năng sẵn có của zalo thôi)\n- Xóa tin nhắn\n- Xóa cuộc trò truyện\n- Lưu file về máy\n- Ẩn tin nhắn =)))\n- Nhắc hẹn\nDaika cứ làm dần, cuối tuần sau em rảnh em test tiếp cho daika"
    },
    {
      "number": 23,
      "title": "fix(ui): \"Đồng bộ tin nhắn\" only refreshes previews — rename, show real progress and errors",
      "state": "CLOSED",
      "createdAt": "2026-11-01T07:10:13Z",
      "closedAt": "2026-11-01T19:06:37Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\nParent: #3 (item 3 — \"Bấm nút đồng bộ chỉ có một toast notification hiện lên, không có pop-up tiến trình, và không có gì xảy ra\").\n\nTrùng: #10 (nội dung \"chưa thể đồng bộ toàn bộ tin nhắn\"), #8 (không đồng bộ được đoạn chat cũ).\n\n## Root cause\nNút gửi `WorkerCmd::RefreshThreads` (`src/gui/modals.rs:73`). Handler (`src/gui/worker.rs:609`) chỉ:\n- validate session + `sync_profile_me`\n- `get_friends`\n- `poll_new_messages` → ~50 tin gần nhất mỗi nhóm / Cloud\n\n**Không** tải lịch sử đầy đủ, **không** phát `GuiEvent` tiến trình, và lỗi bị nuốt bởi `unwrap_or_default()`. Toast đang nói dối n"
    },
    {
      "number": 22,
      "title": "fix(net): zpw_service_map_v3 overrides verified domains — TUI friend list 404s on tt-friend-wpa.zaloapp.com",
      "state": "CLOSED",
      "createdAt": "2026-11-01T07:10:12Z",
      "closedAt": "2026-11-01T10:46:51Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\nParent: #3 (item 2 — `HTTP 404 Not Found from https://tt-friend-wpa.zaloapp.com/api/...`).\n\n## Root cause\nĐịa chỉ API đến từ 3 tầng, và thứ tự ưu tiên hiện tại là **sai**:\n\n| Tầng | Nguồn | Hiện tại |\n|---|---|---|\n| 1 | `endpoints::SERVICE_MAP_V3` — đã verify thật 2026-10-21 | bị ghi đè |\n| 2 | `zpw_service_map_v3` từ server lúc login | **thắng tuyệt đối** (`apply_server_info`, `src/session.rs:535`) |\n| 3 | `session.json` lưu lại | lưu vĩnh viễn cái sai |\n\n`load_from_file()` (`src/session.rs`) chỉ \"heal\" 3/13 domain (`chat`, `conversation`, `sticker`). `friend`, `profile`, `group`,"
    },
    {
      "number": 21,
      "title": "fix(session): network/HTTP errors are treated as \"expired\" and delete session.json",
      "state": "CLOSED",
      "createdAt": "2026-11-01T07:10:10Z",
      "closedAt": "2026-11-01T10:45:59Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\nParent: #3 (item 1 — \"Phiên đăng nhập trong session.json đã hết hạn … tài khoản được log out ngay khi đóng app\").\n\n## Root cause\n`Session::validate_session()` (`src/session.rs:242`) trả `false` cho **mọi** `Err`, kể cả lỗi mạng, HTTP 404/500, sai domain:\n\n```rust\nmatch self.get(&url).await {\n    Ok(resp) => resp.error_code == 0,\n    Err(_) => false,          // network error, 404, parse error -> \"expired\"\n}\n```\n\nCaller rồi xoá thẳng credentials:\n\n| Caller | Hành vi khi `false` |\n|---|---|\n| `src/main.rs:146` (TUI startup) | xoá `session.json` + `threads_cache.json`, `logout()` |\n| `"
    },
    {
      "number": 20,
      "title": "docs: generate user docs site from docs/*.md (mdBook) — deploy blocked on Hostinger access",
      "state": "CLOSED",
      "createdAt": "2026-11-01T07:10:08Z",
      "closedAt": "2026-11-01T19:07:38Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\nParent: #3 (item 4 — \"làm một trang docs về feature parity\").\n\nNgười dùng cuối không đọc GitHub. Docs chỉ nằm trong repo là sai chỗ. Nhưng hiện tại **không có đường ống deploy**:\n\n- `ctdozlite.ctdo.net` là HTML tĩnh, host **Hostinger (hPanel)**, sau Cloudflare.\n- Chỉ có `index.html`, `contributors.html`, `privacy.html`, `disclaimer.html`. Không có trang docs, không có `sitemap.xml`.\n- Repo chỉ có 1 workflow (`ci-release.yml`), không đụng tới website.\n- Người báo issue / contributor **không có credential Hostinger, không sửa được DNS**.\n\nVì vậy issue này **chỉ làm phần sinh docs**, k"
    },
    {
      "number": 19,
      "title": "feat(sync): full message history sync from Zalo cloud",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:57:36Z",
      "closedAt": "2026-11-01T19:07:41Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #3 (item 3)\n- Duplicate report: #10 (\"chỉ mới đồng bộ tin nhắn của My document\")\n\n## Current behaviour\nThe \"Đồng bộ tin nhắn\" button sends `WorkerCmd::RefreshThreads`, which only:\n- validates the session and refreshes the profile,\n- calls `get_friends` to reload the thread list,\n- calls `poll_new_messages`, which merges ~50 recent messages per group / Cloud thread.\n\nIt does **not** download full history, emits **no progress events**, and swallows errors via `unwrap_or_default()`. The toast therefore claims a sync that never happened.\n\n## Scope (design first, implement afte"
    },
    {
      "number": 17,
      "title": "chore(repo): require pull requests on main (branch protection)",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:29:56Z",
      "closedAt": "2026-11-01T19:07:44Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #2\n- Release notes now list **merged PRs only**. Direct commits to `main` appear only via the Full Changelog link, so they are invisible in the release description.\n\n## Problem\nNothing currently prevents direct pushes to `main`, and the repository history up to `v0.0.2` was pushed directly. As long as that is allowed, auto-generated release notes will silently miss changes.\n\nThe current maintainer account used for this work has **pull-only access**, so this cannot be enabled from here.\n\n## Scope (maintainer, admin permission)\nEnable a branch protection rule or repository r"
    },
    {
      "number": 16,
      "title": "docs(release): decide whether to keep a cumulative CHANGELOG.md in the repository",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:26:06Z",
      "closedAt": "2026-11-01T19:07:47Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #2\n- Release notes are now auto-generated by GitHub from merged PRs (`generate_release_notes`).\n- The hand-maintained changelog section in `README.md` was removed to avoid duplication; the README now points to GitHub Releases.\n\n## Problem\nThe repository has **no `CHANGELOG.md`**. Release history exists only on the Releases page, and it is:\n- generated **once** at release creation (it does not update later);\n- **per release**, not cumulative;\n- **PR-only** (direct commits appear only via the Full Changelog link).\n\nSome contributors and downstream packagers expect a versione"
    },
    {
      "number": 15,
      "title": "build(packaging): inject Cargo.toml version into local installer.iss / Info.plist builds",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:26:06Z",
      "closedAt": "2026-11-01T19:07:50Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #2\n- `packaging/windows/installer.iss` and `packaging/macos/Info.plist` no longer contain a real version. They default to the sentinel `0.0.0`.\n- CI injects the real version from `Cargo.toml`:\n  - Windows: `iscc /DMyAppVersion=<version> packaging/windows/installer.iss`\n  - macOS: `plutil -replace CFBundleShortVersionString -string <version> .../Info.plist`\n\n## Problem\nA local packaging run without the CI flags produces installers labelled `0.0.0`. That is safe (it cannot be mistaken for a release) but inconvenient: contributors cannot verify a local build end-to-end withou"
    },
    {
      "number": 14,
      "title": "task(release): categorize auto-generated release notes with .github/release.yml",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:21:09Z",
      "closedAt": "2026-11-01T19:07:52Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #2\n- Related: release notes now rely on `generate_release_notes`, so merged PRs are listed automatically.\n\n## Problem\nGitHub reads `.github/release.yml` to group auto-generated release notes into categories. Categories are matched by **PR labels**, but the upstream repository currently has **no labels configured** (a label taxonomy exists only on the fork). Adding `release.yml` before labels exist would push every PR into a single catch-all category, which is no better than GitHub's default `What's Changed` section.\n\n## Scope\nDo this only after labels are synced to `ctdote"
    },
    {
      "number": 13,
      "title": "task(ci): add dry-run packaging workflow_dispatch",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:05:41Z",
      "closedAt": "2026-11-01T19:07:55Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #2\n- Blocked by: None\n\n## Scope\nAdd a `workflow_dispatch` entry point that builds and packages all platforms without creating a GitHub Release, so release plumbing can be validated without pushing a real `v*` tag.\n\n- Input `version` (optional, default from `Cargo.toml`).\n- Input `publish` (default `false`); the release job is skipped when false.\n- Reuse the single version-propagation mechanism introduced for #2; do not duplicate version logic.\n\n## Acceptance\n- [ ] Manual run from Actions produces `.deb`, `.rpm`, `.AppImage`, `.tar.gz`, `.exe` and `.dmg` named with the inpu"
    },
    {
      "number": 12,
      "title": "task(release): resolve self-updater manifest and manual release assets",
      "state": "CLOSED",
      "createdAt": "2026-11-01T06:05:41Z",
      "closedAt": "2026-11-01T19:07:57Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## Context\n- Parent: #2\n- Blocked by: None\n\n## Evidence\n- Release `v0.0.2` contains `latest.json` (`version: 0.0.2`, `sha256`, `repository`, `notes`) and `ctdozlite-0.0.2-portable-windows-x86_64.exe`.\n- Neither artifact exists in the tagged tree (`git grep latest.json v0.0.2` returns nothing) nor in any workflow.\n- `src/` contains no self-updater code, yet the `v0.0.2` release notes claim in-place auto-update.\n- `latest.json` has 7 downloads, so something may consume it.\n- The other 9 assets in `v0.0.2` are still named `0.0.1`.\n\n## Scope\nDecide and implement one of:\n- (a) Merge the updater sou"
    },
    {
      "number": 10,
      "title": "Đồng bộ tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-11-01T05:23:17Z",
      "closedAt": "2026-11-01T19:08:00Z",
      "labels": [],
      "author": {
        "login": "T1st-isme",
        "name": "",
        "is_bot": false
      },
      "body": "Chưa thể đồng bộ toàn bộ tin nhắn từ zalo, chỉ mới đồng bộ tin nhắn của \"My document\""
    },
    {
      "number": 9,
      "title": "Cập nhật thứ tự nhắn tin sai , không hiện nhóm , tin nhắn được ghim lên đầu nên thêm tự import tin nhắn từ folder có sẵn ( migrate )",
      "state": "CLOSED",
      "createdAt": "2026-11-01T03:39:56Z",
      "closedAt": "2026-11-01T19:08:02Z",
      "labels": [],
      "author": {
        "login": "Khoasoma",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"1019\" height=\"473\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/d8e4d51d-8a44-443a-a07a-da718456655a\" />\n\n\ngửi ảnh hiện url cdn ( nên sửa )\n<img width=\"373\" height=\"546\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/fe2e9f8e-8891-4450-b478-399e7cea2872\" />\n\n\n\nDự án hiện tại đã khá hoàn chỉnh , phần cốt lõi như giao nhận tin nhắn đã hoàn thành , chỉ cần cải thiện về mặt giao diện là được"
    },
    {
      "number": 8,
      "title": "Không có tên nhóm, không đồng bộ được đoạn chat cũ + Lỗi UI cài đặt. Win11",
      "state": "CLOSED",
      "createdAt": "2026-11-01T03:15:47Z",
      "closedAt": "2026-11-01T10:47:11Z",
      "labels": [],
      "author": {
        "login": "slothteabar",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"1220\" height=\"349\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/a36e3289-2329-4852-85c7-ab30ce09fe33\" /> \n\n<img width=\"1224\" height=\"615\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/e2af67ba-1e1b-4063-9ddd-ab1724c32f52\" />"
    },
    {
      "number": 7,
      "title": "[Feature Request] Thêm API hỗ trợ Dev Plugin và Theme",
      "state": "CLOSED",
      "createdAt": "2026-11-01T03:14:54Z",
      "closedAt": "2026-11-01T19:08:05Z",
      "labels": [],
      "author": {
        "login": "Shigure-Ruiseki",
        "name": "",
        "is_bot": false
      },
      "body": "Mình muốn hỏi liệu dự án có dự định cung cấp API để cộng đồng có thể tự phát triển plugin hoặc theme trong tương lai không?\nMình nghĩ nếu có API chính thức thì sẽ rất hữu ích, vì mọi người có thể tự mở rộng tính năng hoặc tùy chỉnh giao diện theo nhu cầu mà không cần phải chỉnh sửa trực tiếp mã nguồn của dự án.\nVí dụ: Custom Sticker Pack sync bằng GD hoặc cloud nào đó, theme sync với gtk và qt"
    },
    {
      "number": 6,
      "title": "Không thể hiển thị được chữ",
      "state": "CLOSED",
      "createdAt": "2026-11-01T02:21:03Z",
      "closedAt": "2026-11-01T10:47:03Z",
      "labels": [],
      "author": {
        "login": "Nghia323223",
        "name": "",
        "is_bot": false
      },
      "body": "Mình dùng nó không hiện được chữ việt, hay tàu, ảnh là link và bấm cũng không làm được hay xem được\nmình chạy trên Fedora 44.\n\n<img width=\"1023\" height=\"696\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/f8b96f48-0504-4815-9dc8-22946c974be6\" />"
    },
    {
      "number": 5,
      "title": "k hiển thị dc chữ tàu, k hiển thị dc ảnh, group nhiều thành viên bị chớp chớp???",
      "state": "CLOSED",
      "createdAt": "2026-11-01T02:18:23Z",
      "closedAt": "2026-11-01T19:08:07Z",
      "labels": [],
      "author": {
        "login": "heroes1412",
        "name": "",
        "is_bot": false
      },
      "body": "chữ tàu thì hiện ô vuông, ảnh thì là 1 cái link, nhưng bấm vào link cũng k xem dc ảnh.\n group nhiều thành viên bị chớp chớp, kiểu bị refresh hay sao đó\nmình chạy trên windows"
    },
    {
      "number": 4,
      "title": "Hiện không đúng giờ",
      "state": "CLOSED",
      "createdAt": "2026-11-01T01:37:39Z",
      "closedAt": "2026-11-01T10:47:08Z",
      "labels": [],
      "author": {
        "login": "tinzisreal",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"877\" height=\"716\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/6f3f2921-d8ff-4e4a-b70d-d01a3126fb48\" />"
    },
    {
      "number": 3,
      "title": "`session.json`, TUI và đồng bộ tin nhắn",
      "state": "CLOSED",
      "createdAt": "2026-10-31T23:34:40Z",
      "closedAt": "2026-11-01T10:47:05Z",
      "labels": [],
      "author": {
        "login": "shinishiho",
        "name": "",
        "is_bot": false
      },
      "body": "1. `⚠️ Phiên đăng nhập trong session.json đã hết hạn. Đang chuyển sang đăng nhập mới…` (trên TUI). Tương tự trong GUI, tài khoản được log out ngay khi đóng app.\n2. TUI trống, không tải được danh sách chat: `Lỗi tải danh sách bạn bè: HTTP 404 Not Found from https://tt-friend-wpa.zaloapp.com/api/...`\n3. Đồng bộ tin nhắn trên GUI: Bấm nút đông bộ chỉ có một toast notification hiện lên, không có pop-up tiến trình, và không có gì xảy ra.\n\nBtw, mình biết phần mềm đang \"beta\", nên nếu được thì bạn hãy làm một trang docs về feature parity nhé, như vậy sẽ tiện hơn cho mn biết cái nào đang hoạt động cái"
    },
    {
      "number": 2,
      "title": "CI release version",
      "state": "CLOSED",
      "createdAt": "2026-10-31T23:24:27Z",
      "closedAt": "2026-11-01T10:46:00Z",
      "labels": [],
      "author": {
        "login": "shinishiho",
        "name": "",
        "is_bot": false
      },
      "body": "CI release đang hardcode version là `0.0.1` thì phải, kết quả là release cho v0.0.2 mà filename vẫn ghi `0.0.1`.\nTrên góc trái GUI hoặc `zalo-rust --version` cũng đều hiện `v0.0.1`.\n\nEdit: có vẻ từ tag 0.0.1 -- 0.0.2 chỉ có commit về CI và docs."
    },
    {
      "number": 1,
      "title": "Bug UI",
      "state": "CLOSED",
      "createdAt": "2026-10-31T15:58:20Z",
      "closedAt": "2026-10-31T17:24:00Z",
      "labels": [],
      "author": {
        "login": "duyan0",
        "name": "",
        "is_bot": false
      },
      "body": "<img width=\"1026\" height=\"638\" alt=\"Image\" src=\"https://github.com/user-attachments/assets/f2c6946f-e15d-40ea-9f69-0f95763a351b\" />"
    }
  ],
  "prs": [
    {
      "number": 445,
      "title": "perf(gui): evict off-screen chat images and decode previews at display size",
      "state": "OPEN",
      "createdAt": "2026-12-28T18:33:24Z",
      "closedAt": null,
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nMở một cuộc trò chuyện nhiều ảnh rồi cuộn xem tin cũ thì RAM tăng dần và không giảm, có thể vượt 1 GB.\n\n- Khung chat dựng lại mọi tin trong cửa sổ render ở mỗi khung hình, kể cả tin ngoài màn hình. Ảnh của chúng đều gọi `mark_texture_used`, nên `ResourceLru` coi là đang dùng và không bao giờ xoá. Hạn mức 64 MB vì vậy không có tác dụng.\n- #443 đã chặn việc *tải* ảnh ngoài màn hình, nhưng ảnh đã tải rồi vẫn bị giữ.\n- Driver OpenGL làm chi phí tăng thêm: trên RTX 3060 Ti, một thumbnail 720×540 có mipmap tốn khoảng 3,9 MB private memory, trong khi dữ liệu"
    },
    {
      "number": 444,
      "title": "fix: lock screen input (#440), context menu (#441), landing auto-fetch (#442) & parallel macOS CI",
      "state": "MERGED",
      "createdAt": "2026-12-28T16:25:19Z",
      "closedAt": "2026-12-28T16:25:23Z",
      "mergedAt": "2026-12-28T16:25:22Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #440, fixes #441, fixes #442.\n\n### Summary\n1. **Lock screen password field height (#440)**\n   - Bounded `render_passcode_field` in `src/gui/app_lock_ui.rs` using `allocate_ui_with_layout(Vec2::new(row_w, 28.0), Layout::right_to_left(Align::Center), ...)` so the password input stays a standard single-line height instead of stretching vertically.\n2. **Bubble context menu layout & items (#441)**\n   - Updated `clamp_context_menu_pos` to flip upward above the pointer when opening downward would overflow the bottom edge, measured actual rendered `outer_menu_rect.height()` into `ctx.data`, and "
    },
    {
      "number": 443,
      "title": "fix: resolve 8 issues (#419, #420, #421, #422, #432, #433, #434, #435)",
      "state": "MERGED",
      "createdAt": "2026-12-28T14:18:15Z",
      "closedAt": "2026-12-28T14:18:19Z",
      "mergedAt": "2026-12-28T14:18:19Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #419, fixes #420, fixes #421, fixes #422, fixes #432, fixes #433, fixes #434, fixes #435.\n\n### Summary\n1. **Sidebar Timestamps & Auto-Focus Composer (#419, #421)**\n   - Switched sidebar timestamp formatting and sort key to `Thread::sidebar_activity_ts()`; stopped assigning `clock()` in `get_groups` and hid unknown timestamps instead of stale `t.time`.\n   - Auto-focused composer on sidebar thread click (including re-clicking active thread) and OS notification activation without stealing focus from in-chat search or right-click Schedule modal.\n2. **Monotonic Read-Point, Notification Dedup "
    },
    {
      "number": 439,
      "title": "fix(gui): decode Zalo CDN JXL natively and fail fast on undecodable image bytes (#432)",
      "state": "MERGED",
      "createdAt": "2026-12-28T09:32:12Z",
      "closedAt": "2026-12-28T16:09:32Z",
      "mergedAt": "2026-12-28T16:09:32Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\nFixes #432 (photos in large groups hang on \"Đang tải ảnh...\" for 60–90s):\n\n- **Native JPEG XL decode in the GUI worker:** `decode_image_with_fallback` now tries the pure-Rust `jxl-oxide` decoder (via the existing `crate::backup::decode_backup_image`, 128 MB alloc limit / 16 MP cap) before falling back to `ffmpeg`. Detection uses JXL magic bytes (codestream + container signatures) or a `.jxl` hint extension, so Zalo CDN payloads render even when returned at the converted `.jpg` URL — and on machines without `ffmpeg` installed, which previously failed every preview decode (66× `image pr"
    },
    {
      "number": 438,
      "title": "fix(endpoints): follow redirect hops by form instead of trusted suffix allowlist (Fixes #436)",
      "state": "MERGED",
      "createdAt": "2026-12-28T05:26:28Z",
      "closedAt": "2026-12-28T06:01:06Z",
      "mergedAt": "2026-12-28T06:01:06Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #436\n\n## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên `v0.2.1-beta3` (đã chứa PR #364), tải/xem trước file trên shard `file-stal-17.dlfl.vn` vẫn lỗi `error following redirect` / \"lỗi mạng không xác định\". Trace host-only cho thấy Zalo 301 từ `file-stal-17.dlfl.vn` sang `file-stal-17.flchat.vn` (rồi 302 sang `file-stal-17-te-vnno-ne-1.flchat.vn`, trả 206 PDF), nhưng `trusted_zalo_redirect_policy()` chỉ follow khi hop mới thuộc `TRUSTED_ZALO_SUFFIXES` — một allowlist vốn chỉ nên dùng cho URL ban đầu do người gửi quyết định.\n\nPR #364 đã thêm `dlfl.vn`/`dlfl.me`/`dlmd.me` cho hop URL ban đầu"
    },
    {
      "number": 437,
      "title": "perf(gui): map system fonts instead of copying them to the heap",
      "state": "OPEN",
      "createdAt": "2026-12-28T05:25:23Z",
      "closedAt": null,
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\n`build_fonts` đọc nguyên file font hệ thống vào heap bằng `std::fs::read`. Chỉ cần gặp một chữ Hán/Kana/Hangul, app nạp cả `NotoSansCJK-Regular.ttc` (19 MB) và giữ đến khi tắt.\n\nThay đổi: thêm `load_system_font()` cho mọi font hệ thống trong `build_fonts`. Hàm này `mmap` file font thay vì chép, nên chỉ những trang được dùng mới nằm trong RAM, chia sẻ được với app khác và hệ điều hành thu hồi được khi thiếu RAM.\n\n- **Chỉ `mmap` khi file thuộc root và group/other không có quyền ghi.** Việc kiểm tra làm trên chính file đã mở. File không đạt, hoặc `mmap` "
    },
    {
      "number": 431,
      "title": "fix(chat): match Zalo emoticon codes to the meaning of their icons",
      "state": "MERGED",
      "createdAt": "2026-12-28T02:32:27Z",
      "closedAt": "2026-12-28T06:01:13Z",
      "mergedAt": "2026-12-28T06:01:13Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nNgười dùng nhận được `:v` nhưng app lại hiện 😏. `text_emoticons_to_emoji` (`src/chat.rs`) đổi mã biểu cảm cổ điển của Zalo sang Unicode emoji, nhưng nhiều mã được gán emoji khác nghĩa với icon gốc: `:b` là mặt mắt trái tim lại hiện 🤓, `/-bd` là dao phay lại hiện 🎂.\n\nBảng ánh xạ được đối chiếu bằng mắt với icon PNG gốc của Zalo PC 26.11.12, tổng cộng 89 mã. PR sửa 33 mã: 28 mã sai nghĩa và 5 mã gần đúng.\n\n**Đổi sang emoji đúng nghĩa (28 mã)**\n\n| Mã | Icon gốc Zalo | Trước | Sau |\n| --- | --- | --- | --- |\n| `b-)` | Cười toe tinh nghịch | 😎 | 😁 |\n| `;p`"
    },
    {
      "number": 430,
      "title": "chore(deps): bump calamine from 0.38.0 to 0.41.0",
      "state": "MERGED",
      "createdAt": "2026-12-28T02:14:36Z",
      "closedAt": "2026-12-28T06:01:32Z",
      "mergedAt": "2026-12-28T06:01:32Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [calamine](https://github.com/tafia/calamine) from 0.38.0 to 0.41.0.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/tafia/calamine/releases\">calamine's releases</a>.</em></p>\n<blockquote>\n<h2>v0.41.0 - 2026-12-24</h2>\n<p>This release continues the hardening of <code>calamine</code> against malformed files,\nand fixes several issues with reading formulas and number formats. It also\nremoves the merge cell functions that were deprecated in 0.36.0.</p>\n<h3>Changed</h3>\n<ul>\n<li>\n<p><strong>Breaking:</strong> Removed the deprecated merge cell functio"
    },
    {
      "number": 429,
      "title": "chore(deps): bump sha2 from 0.10.9 to 0.11.1",
      "state": "CLOSED",
      "createdAt": "2026-12-28T02:14:29Z",
      "closedAt": "2026-12-28T06:01:46Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [sha2](https://github.com/RustCrypto/hashes) from 0.10.9 to 0.11.1.\n<details>\n<summary>Commits</summary>\n<ul>\n<li><a href=\"https://github.com/RustCrypto/hashes/commit/138dc5a05b93f8e49cda177fc6cfd7cc43673e5d\"><code>138dc5a</code></a> Release sha2 v0.11.1 (<a href=\"https://redirect.github.com/RustCrypto/hashes/issues/927\">#927</a>)</li>\n<li><a href=\"https://github.com/RustCrypto/hashes/commit/cf0105661369ca12811082b4fb0904231173c9b6\"><code>cf01056</code></a> sha2: fix <code>unsafe_op_in_unsafe_fn</code> lint, bump MSRV to 1.88 (<a href=\"https://redirect.github.com/RustCrypto/hashes/issues"
    },
    {
      "number": 428,
      "title": "chore(deps): bump hkdf from 0.12.4 to 0.13.0",
      "state": "CLOSED",
      "createdAt": "2026-12-28T02:14:24Z",
      "closedAt": "2026-12-28T06:01:44Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [hkdf](https://github.com/RustCrypto/KDFs) from 0.12.4 to 0.13.0.\n<details>\n<summary>Commits</summary>\n<ul>\n<li><a href=\"https://github.com/RustCrypto/KDFs/commit/bfb3b209abeeaa02277935b167e06bac320b2773\"><code>bfb3b20</code></a> hkdf v0.13.0 (<a href=\"https://redirect.github.com/RustCrypto/KDFs/issues/195\">#195</a>)</li>\n<li><a href=\"https://github.com/RustCrypto/KDFs/commit/8834f332bfb0d2d4baa0a14a771db679078eeea4\"><code>8834f33</code></a> Workspace-level lint configuration (<a href=\"https://redirect.github.com/RustCrypto/KDFs/issues/194\">#194</a>)</li>\n<li><a href=\"https://github.com/"
    },
    {
      "number": 427,
      "title": "chore(deps): bump cbc from 0.1.2 to 0.2.1",
      "state": "CLOSED",
      "createdAt": "2026-12-28T02:14:18Z",
      "closedAt": "2026-12-28T06:01:40Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [cbc](https://github.com/RustCrypto/block-modes) from 0.1.2 to 0.2.1.\n<details>\n<summary>Commits</summary>\n<ul>\n<li><a href=\"https://github.com/RustCrypto/block-modes/commit/2fce5053a789840aa401148b76e01f39fe37de6a\"><code>2fce505</code></a> Implement <code>SetIvState</code> trait (<a href=\"https://redirect.github.com/RustCrypto/block-modes/issues/114\">#114</a>)</li>\n<li><a href=\"https://github.com/RustCrypto/block-modes/commit/e9a033635763b1cc164fcad0a09d311e5d89de5b\"><code>e9a0336</code></a> Release new versions dependent on <code>cipher</code> v0.5 (<a href=\"https://redirect.github.com"
    },
    {
      "number": 426,
      "title": "chore(deps): bump the rust-minor-and-patch group with 6 updates",
      "state": "MERGED",
      "createdAt": "2026-12-28T02:14:14Z",
      "closedAt": "2026-12-28T06:01:37Z",
      "mergedAt": "2026-12-28T06:01:37Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps the rust-minor-and-patch group with 6 updates:\n\n| Package | From | To |\n| --- | --- | --- |\n| [tokio](https://github.com/tokio-rs/tokio) | `1.54.2` | `1.55.0` |\n| [rusty_mp3](https://github.com/Remade-With-Rust/remade_ffmpeg_rs) | `1.3.1` | `1.8.1` |\n| [zstd](https://github.com/gyscos/zstd-rs) | `0.14.5` | `0.14.6` |\n| [getrandom](https://github.com/rust-random/getrandom) | `0.4.3` | `0.4.4` |\n| [zip](https://github.com/zip-rs/zip2) | `9.10.0` | `9.10.1` |\n| [libc](https://github.com/rust-lang/libc) | `0.2.191` | `0.2.192` |\n\nUpdates `tokio` from 1.54.2 to 1.55.0\n<details>\n<summary>Relea"
    },
    {
      "number": 425,
      "title": "ci(deps): bump actions/configure-pages from 5 to 6",
      "state": "MERGED",
      "createdAt": "2026-12-28T02:13:29Z",
      "closedAt": "2026-12-28T06:01:28Z",
      "mergedAt": "2026-12-28T06:01:28Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "github_actions",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [actions/configure-pages](https://github.com/actions/configure-pages) from 5 to 6.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/actions/configure-pages/releases\">actions/configure-pages's releases</a>.</em></p>\n<blockquote>\n<h2>v6.0.0</h2>\n<h1>Changelog</h1>\n<ul>\n<li>upgrade to node 24 <a href=\"https://github.com/salmanmkc\"><code>@​salmanmkc</code></a> (<a href=\"https://redirect.github.com/actions/configure-pages/issues/186\">#186</a>)</li>\n<li>Upgrade IA Publish <a href=\"https://github.com/Jcambass\"><code>@​Jcambass</code></a> (<a href=\"https"
    },
    {
      "number": 424,
      "title": "ci(deps): bump actions/upload-pages-artifact from 3 to 5",
      "state": "MERGED",
      "createdAt": "2026-12-28T02:13:26Z",
      "closedAt": "2026-12-28T06:01:23Z",
      "mergedAt": "2026-12-28T06:01:23Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "github_actions",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [actions/upload-pages-artifact](https://github.com/actions/upload-pages-artifact) from 3 to 5.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/actions/upload-pages-artifact/releases\">actions/upload-pages-artifact's releases</a>.</em></p>\n<blockquote>\n<h2>v5.0.0</h2>\n<h1>Changelog</h1>\n<ul>\n<li>Update upload-artifact action to version 7 <a href=\"https://github.com/Tom-van-Woudenberg\"><code>@​Tom-van-Woudenberg</code></a> (<a href=\"https://redirect.github.com/actions/upload-pages-artifact/issues/139\">#139</a>)</li>\n<li>feat: add <code>include-hidd"
    },
    {
      "number": 423,
      "title": "ci(deps): bump actions/upload-artifact from 4 to 7",
      "state": "MERGED",
      "createdAt": "2026-12-28T02:13:22Z",
      "closedAt": "2026-12-28T06:01:18Z",
      "mergedAt": "2026-12-28T06:01:18Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "github_actions",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [actions/upload-artifact](https://github.com/actions/upload-artifact) from 4 to 7.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/actions/upload-artifact/releases\">actions/upload-artifact's releases</a>.</em></p>\n<blockquote>\n<h2>v7.0.0</h2>\n<h2>v7 What's new</h2>\n<h3>Direct Uploads</h3>\n<p>Adds support for uploading single files directly (unzipped). Callers can set the new <code>archive</code> parameter to <code>false</code> to skip zipping the file during upload. Right now, we only support single files. The action will fail if the glob passed"
    },
    {
      "number": 418,
      "title": "fix: resolve 5 remaining bug issues (#388, #393, #401, #403, #407)",
      "state": "MERGED",
      "createdAt": "2026-12-27T18:08:32Z",
      "closedAt": "2026-12-27T18:08:37Z",
      "mergedAt": "2026-12-27T18:08:37Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #388, fixes #393, fixes #401, fixes #403, fixes #407.\n\n### Summary\n1. **Scheduler & Reminders (#388, #393)**\n   - Separated failed scheduled messages from pending `Tiếp theo:` banner via `summarize_thread_scheduled` / `format_thread_schedule_banner`.\n   - Replaced pre-send delete on \"Gửi ngay\" with atomic `claim_scheduled_message_now` (`sending`) + `WorkerCmd::SendScheduledNow`, preserving rows on failure and enabling retry.\n   - Fixed reminder quick presets (`Mai 8h` always targets tomorrow 08:00, dynamic `Today18h` label) and persisted `remind_custom_error` validation state in the pick"
    },
    {
      "number": 417,
      "title": "fix(schedule): isolate schedule modal draft and show edited item recipient (#386)",
      "state": "MERGED",
      "createdAt": "2026-12-27T17:38:58Z",
      "closedAt": "2026-12-27T17:39:04Z",
      "mergedAt": "2026-12-27T17:39:04Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #386.\n\n- **Show edited item's recipient (`src/gui/modals.rs`):** Added `resolve_schedule_modal_target` so when editing an existing scheduled message (`schedule_editing_id == Some(id)`), the modal header displays that item's own recipient (`thread_name`, `is_group`) with a `(đang sửa lịch)` indicator instead of the currently open chat.\n- **Isolate schedule editor from chat composer (`src/gui.rs`, `src/gui/modals.rs`, `src/gui/workspace.rs`):** Bound the modal's `TextEdit::multiline` to a dedicated `schedule_draft_text` buffer instead of `self.input_message`. Clicking **Sửa**, saving an ed"
    },
    {
      "number": 416,
      "title": "fix(edit): abort message edit when recalling original fails (#389)",
      "state": "MERGED",
      "createdAt": "2026-12-27T17:27:19Z",
      "closedAt": "2026-12-27T17:27:24Z",
      "mergedAt": "2026-12-27T17:27:24Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #389.\n\n- **Checked recall before replacement (`src/gui/worker.rs`):** Extracted `execute_edit_commit` + `EditCommitOutcome`. When `recall_message` fails (network error or non-zero `error_code`), the worker aborts immediately without calling `send_message_with_client_id` / `send_group_message_with_client_id` and emits `GuiEvent::MessageEditFailed`.\n- **Preserve original message & user's edit text (`src/gui.rs`):** `GuiEvent::MessageEditFailed` leaves the original message untouched, restores the user's edited text into the composer (or thread draft if switched away), and displays the failu"
    },
    {
      "number": 415,
      "title": "fix(gui): clamp poll detail modal width, fix sidebar filter tab clipping, and reset scroll on search (#414)",
      "state": "MERGED",
      "createdAt": "2026-12-27T16:46:16Z",
      "closedAt": "2026-12-27T16:46:20Z",
      "mergedAt": "2026-12-27T16:46:20Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Addresses the UI bugs reported in #414 (keeping #414 open for the remaining feature proposals):\n\n- **#414 item 9 (Poll detail modal overflow hiding `[X]`):** Added `.max_width(max_w)`, clamped `ui.set_width` / `ui.set_max_width` on both the modal body and `ScrollArea`, and wrapped voter chips inside a bounded `Layout::left_to_right(...).with_main_wrap(true)` with label truncation so large polls never stretch off-screen or hide the close button.\n- **#414 item 5 (Sidebar `Nhóm` filter tab clipping):** Computed compact tab sizing/spacing from `effective_tab_w = avail_tab_w - right_reserve` regard"
    },
    {
      "number": 413,
      "title": "fix(perf): stop OpenGL repaints while parked in Windows tray, compact Windows heap, and suppress broken image decode loops",
      "state": "OPEN",
      "createdAt": "2026-12-27T08:51:41Z",
      "closedAt": null,
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên `v0.2.1-beta2+` (sau khi đã có PR #383, PR #405, `mem_compact.rs`, `texture_lru` và `shrink_idle_textures`), vẫn còn 3 khoảng trống khiến **Private Memory** trên Windows (đặc biệt qua các arena 16 MB của driver Intel OpenGL) có thể phình lớn (>20 GB theo thời gian) và CPU/RAM tiếp tục tăng khi ẩn app xuống system tray:\n\n1. **Vẫn chạy chu kỳ `RequestPaintWhileHidden` / dựng khung OpenGL (`SwapBuffers`) và còn sót texture tạm khi parked trong Windows tray (`src/gui.rs`, `src/gui/color_emoji.rs`)**\n   - **Nguyên nhân:** `request_hidden_ui_pass()` đị"
    },
    {
      "number": 411,
      "title": "fix(reminders): keep due reminders persisted, add 15m snooze, and preserve unloaded jump targets (#394)",
      "state": "MERGED",
      "createdAt": "2026-12-26T19:25:12Z",
      "closedAt": "2026-12-26T19:25:16Z",
      "mergedAt": "2026-12-26T19:25:16Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #394.\n\n- **Non-destructive due claim (\\src/store.rs\\):** Added idempotent \\\notified_at\\ column to \\message_reminders\\; \\claim_due_reminders\\ now marks \\\notified_at = now_sec\\ instead of \\DELETE\\ing due rows, so reminders still notify once while staying persisted in SQLite until viewed or deleted.\n- **Snooze + safe dismiss (\\src/gui/workspace.rs\\):** Added \\Nhắc +15p\\ (\\snooze_reminders\\ resets \\due_at\\ + \\\notified_at = 0\\) alongside \\Để sau\\ (hides banner while keeping all due reminders visible in *Danh sách nhắc*).\n- **Preserve unloaded jump targets (\\src/gui.rs\\):** \\jump_to_reminder\\ "
    },
    {
      "number": 410,
      "title": "fix(search): deduplicate sidebar hits by (thread_id, msg_id) and share structured filter syntax in-chat (#396)",
      "state": "MERGED",
      "createdAt": "2026-12-26T19:00:33Z",
      "closedAt": "2026-12-26T19:00:38Z",
      "mergedAt": "2026-12-26T19:00:38Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #396.\n\n- **Cross-thread / multi-hit dedup:** Added \\merge_sidebar_search_hits\\ keying by \\(thread_id, msg_id)\\ (with \\(thread_id, normalize_ts_ms(ts), text)\\ fallback when \\msg_id\\ is empty), so identical-text messages across different threads or with distinct \\msg_id\\s are never dropped when merging RAM + SQLite/FTS5 hits.\n- **Structured filter parity (\\\from:\\, \\has:\\, \\in:\\, \\\before:\\, \\\u0007fter:\\, \\is:\\, phrases, hashtags, Vietnamese diacritics):** Added \\message_matches_search_query\\ / \\message_matches_raw_query\\ backed by \\crate::store::parse_search_query\\ and wired both sidebar RAM se"
    },
    {
      "number": 409,
      "title": "fix(gui): resolve saved modal, edit history, hotkeys, empty folders, and image viewer zoom (#395 #397 #398 #399 #402)",
      "state": "MERGED",
      "createdAt": "2026-12-26T17:23:19Z",
      "closedAt": "2026-12-26T17:23:24Z",
      "mergedAt": "2026-12-26T17:23:24Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #395, fixes #397, fixes #398, fixes #399, fixes #402.\n\n- **#395**: Set \\saved_modal_open = true\\ on \\★ Đã lưu\\ click; validate optional due-date edits without silently falling back or clearing input.\n- **#397**: Transactionally migrate \\message_edits\\ rows from \\old_msg_id\\ to \\\new_msg_id\\ (including chained edits) and normalize ms/sec timestamps via \\\normalize_ts_ms\\.\n- **#398**: Remove stale \\Ctrl/Cmd+Shift+X\\ screenshot trigger (keeps RTF toggle clean) and replace active text selection on \\Shift+Enter\\.\n- **#399**: Expose compact Chat Folders manage entry on sidebar filter row and thr"
    },
    {
      "number": 408,
      "title": "feat(llm): add martllm to the vendor registry",
      "state": "MERGED",
      "createdAt": "2026-12-26T12:35:55Z",
      "closedAt": "2026-12-26T16:41:09Z",
      "mergedAt": "2026-12-26T16:41:09Z",
      "labels": [],
      "author": {
        "login": "al-global-tech",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nDisclosure: I work on MartLLM, so this adds our own endpoint to the vendor registry.\n\nFollows the `atlascloud` entry (#372):\n\n- `VENDOR_REGISTRY`: `martllm`, base URL `https://api.martllm.com/v1`, env key `MARTLLM_API_KEY`, starter models `deepseek/deepseek-v4-flash` and `google/gemini-3.8-flash` (both checked against the live `/v1/models` list).\n- `tests/llm_vendor_registry_regressions.rs`: registry lookup, case-insensitive lookup + env key, starter model listing.\n- `CHANGELOG.md`: line under Unreleased, in Vietnamese like the neighbouring entries.\n\n## Verification\n\n- `cargo test "
    },
    {
      "number": 406,
      "title": "fix(media): keep multi-line quoted CSV cells in one preview row (#400)",
      "state": "MERGED",
      "createdAt": "2026-12-26T06:05:49Z",
      "closedAt": "2026-12-26T16:41:03Z",
      "mergedAt": "2026-12-26T16:41:02Z",
      "labels": [],
      "author": {
        "login": "mvanhorn",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nFixes #400.\n\nMột ô CSV trong dấu ngoặc kép có xuống dòng (`\"Line A\\r\\nLine B\"`) bị bảng xem trước tách thành hai hàng: hàng ID 1 dừng ở `Line A`, hàng tiếp theo bắt đầu bằng `Line B,250`, nên số tiền 250 rơi vào cột đầu tiên.\n\nNguyên nhân gốc: `parse_sheets_from_text` (`src/doc_preview.rs`) tách CSV bằng `text.lines()` trước khi `split_delimited_line` theo dõi dấu ngoặc kép, nên trạng thái `in_quotes` bị đặt lại ở mỗi dòng vật lý. Giới hạn `MAX_SHEET_ROWS` cũng được tính theo dòng vật lý chứ không theo bản ghi. Lỗi xảy ra với cả xuống dòng CRLF lẫn LF"
    },
    {
      "number": 405,
      "title": "perf(linux): return freed worker-thread memory to the OS",
      "state": "MERGED",
      "createdAt": "2026-12-26T05:03:02Z",
      "closedAt": "2026-12-26T16:40:56Z",
      "mergedAt": "2026-12-26T16:40:56Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Linux (glibc), app giữ khoảng 530–540 MB RSS dù dữ liệu đang dùng thật chỉ khoảng 80 MB.\n\n- Mỗi luồng giải mã ảnh có arena riêng (mặc định tối đa 8 arena mỗi nhân CPU).\n- glibc tự nâng ngưỡng `mmap`/trim sau khi giải phóng khối lớn, nên buffer ảnh tiếp theo nằm trong arena và không được trả lại hệ điều hành.\n- Phần trống nằm ở đỉnh các arena phụ. `malloc_trim(0)` trong `trim_process_memory` không trả lại phần này. Trên tiến trình thật, 293/294 MB trống nằm đúng ở đó.\n\nThay đổi: thêm `mem_compact::configure_allocator()`, gọi ở đầu `main()` trước k"
    },
    {
      "number": 404,
      "title": "fix(chat): stop chat.delete events from blanking sidebar previews",
      "state": "MERGED",
      "createdAt": "2026-12-26T04:33:48Z",
      "closedAt": "2026-12-26T16:41:15Z",
      "mergedAt": "2026-12-26T16:41:15Z",
      "labels": [],
      "author": {
        "login": "trungdev05",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nSau khi mở lại app, một số hội thoại có tin nhắn vẫn hiện **\"Chưa có tin nhắn\"** ở sidebar, kèm giờ của lần xóa tin thay vì giờ của tin cuối.\n\nNguyên nhân: `parse_chat_message_for_account` gán `chat.delete` thành `MessageKind::Text`. Các bộ lọc `MessageKind::Delete` thêm cho #353 vì vậy không nhận ra sự kiện này trên đường polling/preview. Sự kiện bị lưu vào SQLite thành dòng `chat.text` rỗng, rồi `hydrate_thread_summaries` lấy dòng đó làm tin mới nhất.\n\nThay đổi:\n\n- `src/chat.rs`: gán đúng `MessageKind::Delete` cho `chat.delete` / `chat.deleted` / `-"
    },
    {
      "number": 392,
      "title": "feat(plugin): add P2P board games plugin (Caro, Xiangqi, Chess)",
      "state": "OPEN",
      "createdAt": "2026-12-26T02:52:21Z",
      "closedAt": null,
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nPR này đề xuất **một tính năng mới hoàn toàn độc lập** dưới dạng **plugin built-in (`ctdozlite.board-games`)**, cho phép hai người dùng `ctdozlite` chơi **Cờ Caro (15×15)**, **Cờ Tướng (9×10)** và **Cờ Vua (8×8)** trực tiếp theo mô hình **P2P ngay trong cửa sổ chat 1-1**, truyền trạng thái qua kênh tin nhắn văn bản thông thường nhưng **ẩn hoàn toàn các gói tin trạng thái** khỏi giao diện chat.\n\n> **Lưu ý cho maintainers về mức độ ảnh hưởng & nhánh đích:**\n> - Đây là **tính năng mới hoàn toàn (additive)**, được tách riêng trong `src/board_games/` và `s"
    },
    {
      "number": 391,
      "title": "fix(gui): keep pending media on the chat that started composing",
      "state": "MERGED",
      "createdAt": "2026-12-25T19:24:13Z",
      "closedAt": "2026-12-28T16:09:27Z",
      "mergedAt": "2026-12-28T16:09:27Z",
      "labels": [],
      "author": {
        "login": "JayChauhan2",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nFixes #384.\n\nSwitching from chat A to chat B kept A's pending images on the shared composer queue, and a voice note took its recipient from whichever chat was open when recording stopped. The next **Gửi** could send A's image, with B's text as the caption, or A's recording, to B. Switching itself did not send anything.\n\nRoot cause:\n- `switch_thread_with_draft` saved and restored the text draft, but `pending_attachments` was one queue for every conversation.\n- Picker, paste, drop, and screenshot results were queued onto whatever chat was open when prep"
    },
    {
      "number": 390,
      "title": "fix(gui): don't resend an unchanged message when saving an edit (#385)",
      "state": "MERGED",
      "createdAt": "2026-12-25T18:52:20Z",
      "closedAt": "2026-12-26T16:40:50Z",
      "mergedAt": "2026-12-26T16:40:50Z",
      "labels": [],
      "author": {
        "login": "JayChauhan2",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nFixes #385.\n\nIn edit mode, pressing **Gửi** (or Enter) without changing the text sent the same text again as a brand-new message, while the original stayed in the chat, so the other side got it twice.\n\nRoot cause: in the composer send handler (`src/gui/workspace.rs`), the edit branch only committed when `text != em.old_text`. When the text was unchanged it fell through to `else if !text.is_empty()`, which sends `WorkerCmd::SendMessage`. That fallback was meant for an edit that no longer belongs to the open thread, but it also caught the unchanged case"
    },
    {
      "number": 383,
      "title": "fix(gui): stop idle repaint loop, hide parked tray window, restore emoji font (#379 #380 #381 #382)",
      "state": "MERGED",
      "createdAt": "2026-12-25T17:01:57Z",
      "closedAt": "2026-12-25T17:06:28Z",
      "mergedAt": "2026-12-25T17:06:28Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt\nSửa 3 lỗi hiệu năng/hiển thị của v0.2.0 trên Windows.\n\n### #379 — CPU/GPU cao khi app mở mà không thao tác\n- **Nguyên nhân (đã đo):** `sync_window_styles` gỡ `WS_EX_WINDOWEDGE` khỏi cửa sổ chính mỗi frame, nhưng Windows tự gắn lại bit này cho mọi cửa sổ có caption/thickframe. Hai bên giằng co nên `ensure_windows_frameless_subclass` gọi `request_repaint()` mỗi frame (~60 fps liên tục, 2.049 lần đổi style trong 35 giây theo `ctx.repaint_causes()`).\n- **Sửa:** `desired_ex_style_bits` giữ `WS_EX_WINDOWEDGE` cho cửa sổ chính (viền vẫn do subclass tự vẽ); popup vẫn gỡ như cũ. Có unit test"
    },
    {
      "number": 378,
      "title": "fix(group): parse and display group membership and metadata control event notices",
      "state": "MERGED",
      "createdAt": "2026-12-25T10:24:24Z",
      "closedAt": "2026-12-25T18:13:18Z",
      "mergedAt": "2026-12-25T18:13:18Z",
      "labels": [],
      "author": {
        "login": "michaelphung-03",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Extract real-time and polled `act_type == \"group\"` control events (`join`, `leave`, `remove_member`, `block_member`, `add_admin`, `remove_admin`, `update`, `update_avatar`, `new_link`, ignoring Zalo's duplicate `join_reject`) from both WebSocket (`cmd 601`/`602`/`603`) and HTTP `lp_control` (`getControllFromPolling`).\n- Render localized Vietnamese system notices in the group timeline as centered system pills (`MessageKind::System`), persist them in SQLite as `chat.system` with deterministic FNV-1a IDs (`sys_grp_*`) so WS + `lp_control` deliveries never duplicate, and avoid bumping"
    },
    {
      "number": 376,
      "title": "feat(poll): persist group.poll metadata in SQLite and upgrade group poll UI/workflows",
      "state": "MERGED",
      "createdAt": "2026-12-25T10:12:19Z",
      "closedAt": "2026-12-25T18:10:40Z",
      "mergedAt": "2026-12-25T18:10:40Z",
      "labels": [],
      "author": {
        "login": "michaelphung-03",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Fix SQLite persistence & hydration bug where `group.poll` messages were saved as `chat.text`, losing `pollId` metadata and `MessageKind::System` after restart, so poll bubbles degraded to plain text.\n- Recover legacy plain-text poll notices already stored in SQLite via `/api/board/list` question matching (`extract_legacy_poll_question_from_text` + `normalize_poll_question`).\n- Upgrade the group poll experience to match official Zalo Desktop:\n  - **Rich Poll Card** (`src/gui/poll_card.rs`): progress bars with vote counts & percentages, stacked mini voter initial avatars, clickable "
    },
    {
      "number": 375,
      "title": "fix(unread): exclude muted threads' ordinary unread counts from global badges",
      "state": "MERGED",
      "createdAt": "2026-12-25T10:05:12Z",
      "closedAt": "2026-12-25T17:42:05Z",
      "mergedAt": "2026-12-25T17:42:05Z",
      "labels": [],
      "author": {
        "login": "michaelphung-03",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Exclude ordinary unread messages in muted conversations from global unread counters (taskbar/window icon badge, dock/tray counter, left-rail Messages badge, window title unread prefix, folder tab totals, and incoming summary notifications).\n- Keep per-thread unread badges visible in the conversation list so users can still inspect muted groups at a glance.\n- Preserve global unread counting for unread `@mention` / `@All` messages targeting the logged-in user in muted groups, and resume normal counting once a timed mute expires.\n\n## Key Changes\n- `src/unread.rs`: Added `thread_globa"
    },
    {
      "number": 372,
      "title": "feat(llm): add Atlas Cloud to the vendor registry",
      "state": "MERGED",
      "createdAt": "2026-12-25T01:40:43Z",
      "closedAt": "2026-12-25T18:08:24Z",
      "mergedAt": "2026-12-25T18:08:24Z",
      "labels": [],
      "author": {
        "login": "binyangzhu000-sudo",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nAdds [Atlas Cloud](https://www.atlascloud.ai/docs?utm_source=github&utm_medium=link&utm_campaign=ctdozlite) as a named OpenAI-compatible provider in the `VENDOR_REGISTRY` of `src/llm.rs` (the registry added in #144), wired exactly like the other gateways (`siliconflow`, `novita`, `openrouter`...). The registry feeds `/provider`, `/model`, `fetch_models` and the env-key convention, so no other file needs to change.\n\nDisclosure: I work at Atlas Cloud.\n\n- `src/llm.rs`: new `VendorDef { name: \"atlascloud\", base_url: \"https://api.atlascloud.ai/v1\", env_key"
    },
    {
      "number": 371,
      "title": "fix(ui): show the unread badge on the Windows tray icon",
      "state": "MERGED",
      "createdAt": "2026-12-24T21:41:19Z",
      "closedAt": "2026-12-25T17:14:44Z",
      "mergedAt": "2026-12-25T17:14:44Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nFixes #370.\n\nKhi app thu xuống khay hệ thống Windows, icon khay luôn là logo tĩnh nên không biết đang có tin chưa đọc. Nguyên nhân:\n\n- `update_frame` chỉ cập nhật huy hiệu Taskbar khi app **không** nằm ở khay.\n- `Tray` chỉ có một `HICON` tĩnh và không có đường cập nhật số tin.\n\nThay đổi:\n\n- `src/gui/theme.rs`: `render_tray_icon_with_badge(size, count)` vẽ logo + huy hiệu đỏ (`1`..`99+`) ở **đúng kích thước icon khay**. Icon 64 px sẵn có của cửa sổ khi thu xuống 16 px thì không đọc được số. Font 3x5 được tách ra để dùng chung.\n- `src/gui/windows_tray.r"
    },
    {
      "number": 369,
      "title": "fix(linux): install updates of .deb and .rpm builds through the package manager",
      "state": "MERGED",
      "createdAt": "2026-12-24T11:02:47Z",
      "closedAt": "2026-12-24T15:50:17Z",
      "mergedAt": "2026-12-24T15:50:17Z",
      "labels": [],
      "author": {
        "login": "hotamago",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Linux, nếu cài ctdozlite bằng `.deb` hoặc `.rpm`, bấm **Cập nhật ngay** thì app báo \"Đã tải và mở bộ cài đặt\" nhưng không có gì được cập nhật. Tôi gặp lỗi này khi cập nhật bản `.deb` 0.1.9 lên 0.2.0: `dpkg` vẫn ghi 0.1.9, còn trong `~/Downloads` có thêm một file AppImage.\n\n- `select_platform_asset_score` cho AppImage điểm cao nhất trên Linux, bất kể app được cài bằng gì.\n- `/usr/bin/ctdozlite` thuộc root nên không thay tại chỗ được. App lưu AppImage vào `~/Downloads`, gọi `xdg-open` rồi coi như xong.\n- Có thêm một lỗi ở bước khởi động lại. Tiến t"
    },
    {
      "number": 368,
      "title": "fix(call): suppress incoming call window for outgoing calls from other devices (#366)",
      "state": "MERGED",
      "createdAt": "2026-12-24T10:09:03Z",
      "closedAt": "2026-12-24T15:49:42Z",
      "mergedAt": "2026-12-24T15:49:42Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary & Root Cause\n\nFixes #366.\n\n### Root Cause\nWhen the user places an outgoing 1-1 or group call from the native Zalo mobile app while `ctdozlite` is open on PC, `ctdozlite` has `active_call == None`. Two bugs in `src/call.rs` caused the PC incoming call window to pop up:\n\n1. **Synthetic `request` fabrication from `answer` / `group_answer` when idle (`src/call.rs`):**\n   When the callee's device sends `act: \"answer\"` or `\"group_answer\"` (`status: 5` ringing/benign, `status: 0` answered with `sessId`/`extendData`, or `status: 3` declined with media), `is_from_peer` evaluated to `true`, s"
    },
    {
      "number": 367,
      "title": "feat(gui): click pending image attachment to zoom preview and remove via X badge",
      "state": "MERGED",
      "createdAt": "2026-12-24T09:16:44Z",
      "closedAt": "2026-12-25T17:39:42Z",
      "mergedAt": "2026-12-25T17:39:42Z",
      "labels": [],
      "author": {
        "login": "michaelphung-03",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nCải thiện trải nghiệm xem lại ảnh chờ gửi trong thanh đính kèm của composer (`pending_attachments`):\n\n- **Nguyên nhân UX trước đây:** Bấm trực tiếp vào thumbnail ảnh đang chờ gửi sẽ xoá ngay tệp khỏi hàng đợi, khiến người dùng không thể phóng to kiểm tra nội dung ảnh (đặc biệt là ảnh chụp màn hình / ảnh dán từ clipboard) trước khi gửi và dễ bấm nhầm làm mất ảnh.\n- **Thay đổi:**\n  1. **Decode ảnh xem trước giữ nguyên tỷ lệ (`src/gui/attachments.rs`, `src/gui.rs`):** Thêm `decode_full_preview_image(path)` và `MAX_PREVIEW_EDGE = 2560`, decode ảnh ở độ ph"
    },
    {
      "number": 365,
      "title": "fix(mention): fix group @mention/@All picker, wire protocol, and muted alerts",
      "state": "MERGED",
      "createdAt": "2026-12-24T09:15:56Z",
      "closedAt": "2026-12-25T18:16:25Z",
      "mergedAt": "2026-12-25T18:16:25Z",
      "labels": [],
      "author": {
        "login": "michaelphung-03",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nKhắc phục triệt để luồng `@mention` và `@All` trong nhóm chat (từ picker trong composer, độ tin cậy danh sách thành viên, wire protocol gửi lên Zalo, tới highlight lạc quan và thông báo vượt mute):\n\n1. **Bug picker không mở khi gõ `@` trần (`src/gui.rs`, `src/gui/workspace.rs`):**\n   - `dismissed_mention_suggest_for` trước đây là `String` khởi tạo bằng `\"\"`. Khi người dùng gõ `@`, query trích xuất là `\"\"`, khớp đúng điều kiện bỏ qua `&self.dismissed_mention_suggest_for != query`, khiến popup không bao giờ mở cho `@` trần (gồm cả `@All`).\n   - Đổi sang"
    },
    {
      "number": 364,
      "title": "fix(endpoints): allow Zalo file/video CDN suffixes dlfl.vn/dlfl.me/dlmd.me for downloads (#363)",
      "state": "MERGED",
      "createdAt": "2026-12-24T07:49:00Z",
      "closedAt": "2026-12-24T09:50:32Z",
      "mergedAt": "2026-12-24T09:50:32Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nFixes #363.\n\nBấm **Xem trước** trên file do người khác gửi trực tiếp thì app báo `Từ chối xem trước URL ngoài hệ thống Zalo.`, nhưng cùng file đó forward bằng Zalo điện thoại vào *Cloud của tôi* thì xem được trong ctdozlite.\n\nNguyên nhân gốc: allowlist tải/xem trước (`TRUSTED_ZALO_SUFFIXES` trong `src/endpoints.rs`, thêm ở `97984a4`) thiếu các suffix CDN storage của Zalo:\n\n- `file-stal-*.dlfl.vn` và `*.dlfl.me` — phục vụ file đính kèm đến;\n- `video-stal-*.dlmd.me` — phục vụ video đến (đang bị chặn ở đường tải media dùng chung allowlist).\n\nĐối chứng tr"
    },
    {
      "number": 362,
      "title": "feat(gui): global Ctrl+Alt+S screenshot overlay with annotations and resident helper process",
      "state": "MERGED",
      "createdAt": "2026-12-24T05:28:26Z",
      "closedAt": "2026-12-25T18:08:18Z",
      "mergedAt": "2026-12-25T18:08:18Z",
      "labels": [],
      "author": {
        "login": "khanh-clumsy",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nBổ sung công cụ chụp màn hình toàn cục cho Windows, thay vì chỉ gọi công cụ hệ điều hành khi app đang focus:\n\n- Đăng ký hotkey toàn cục `Ctrl+Alt+S` (và giữ `Alt+A`, `Ctrl+Shift+A`, nút Camera làm fallback/local).\n- Chụp toàn bộ desktop thành ảnh tĩnh, mở overlay chọn vùng; làm tối ngoài vùng chọn; vẽ khung đỏ, mũi tên, chèn chữ trực tiếp tại vị trí click (không viền, không auto-wrap; `Enter` mới xuống dòng, `Xong`/`Ctrl+Enter`/click ra ngoài để chốt).\n- Chữ đã tạo có thể bấm để sửa hoặc rê/kéo để di chuyển; `Ctrl+Z` hoàn tác nhanh.\n- Thanh công cụ gọ"
    },
    {
      "number": 359,
      "title": "refactor(chat): unify preview and group history merges through merge_thread_into",
      "state": "CLOSED",
      "createdAt": "2026-12-23T14:16:39Z",
      "closedAt": "2026-12-28T16:54:36Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n- Trước đây `src/chat.rs` có 3 thân hàm merge tin nhắn RAM viết lặp độc lập (`merge_thread_into`, `merge_previews_for_account`, `merge_group_history`), dẫn đến lệch hành vi giữa các đường nhận tin:\n  - `merge_previews_for_account` và `merge_group_history` bỏ qua `allows_media_restore()` và `is_vanished_message()`, khiến replay cũ từ poll/group history gắn lại media lên tin gửi đi đã thu hồi hoặc đổi tin vanish thành `[Đã thu hồi]`.\n  - `merge_previews_for_account` ghi đè thẳng `reaction_summaries` sau `merge_reaction_metadata()`, làm mất authoritative "
    },
    {
      "number": 358,
      "title": "fix(gui): restore clipboard, hidden-window updates and colour emoji after egui 0.38",
      "state": "CLOSED",
      "createdAt": "2026-12-23T09:09:16Z",
      "closedAt": "2026-12-23T13:58:00Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nBa lỗi phát sinh sau khi nâng cấp egui 0.38.1 (#340), đều không gây lỗi biên dịch:\n\n1. **Sao chép và mở liên kết không ra ngoài app.** `eframe` 0.38 tách `clipboard` và `links` thành feature riêng, mà `default-features = false` tắt cả hai. Trên Windows, `cargo tree` cho thấy `egui-winit` chỉ còn `[bytemuck, wayland, x11]`, nên `copy_text`, `open_url` và `hyperlink_to` không có tác dụng ngoài app. Sửa: bật lại hai feature. `Cargo.lock` thêm `webbrowser` và các gói clipboard cho Wayland.\n2. **Cửa sổ ẩn hoặc thu nhỏ ngừng xử lý tin và thông báo.** Khi đó"
    },
    {
      "number": 357,
      "title": "fix(chat): notify members tagged in group messages",
      "state": "CLOSED",
      "createdAt": "2026-12-23T08:56:54Z",
      "closedAt": "2026-12-25T18:16:27Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTag một người trong nhóm rồi gửi: người nhận chỉ thấy chữ `@Tên` như tin thường, người được tag không có thông báo.\n\nKhi chọn tên trong danh sách gợi ý, ô soạn chỉ chèn chữ `@Tên` và bỏ mất user ID. Mọi tin nhóm sau đó đi qua `/api/group/sendmsg`, không có `mentionInfo`.\n\n- Ô soạn giữ user ID của từng tag, theo dõi vị trí khi người dùng sửa chữ, và giữ tag của bản nháp khi chuyển hội thoại (`src/outgoing_mentions.rs`).\n- Tin nhóm có tag đi qua `/api/group/mention` kèm `mentionInfo`. Tin không có tag vẫn dùng `/api/group/sendmsg` như cũ.\n- Trả lời tron"
    },
    {
      "number": 356,
      "title": "feat(group): show join, leave, add and remove notices in group chats",
      "state": "CLOSED",
      "createdAt": "2026-12-23T08:21:04Z",
      "closedAt": "2026-12-25T18:13:21Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "Group membership changes arrive as act_type \"group\" control events, which were never read. Parse join, leave, remove_member and block_member from the WebSocket control frames and lp_control, and show each as a centred system row in the group thread. Row ids are deterministic so an event received on both channels merges into one row.\n\n\nClaude-Session: https://claude.ai/code/session_019XS1N8HWPvcabZwvVBCJHg\n\n## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\n\n## Kiểm tra bằng mã đã thêm ("
    },
    {
      "number": 352,
      "title": "fix(gui): handle tray restore during eframe logic pass",
      "state": "MERGED",
      "createdAt": "2026-12-22T17:01:48Z",
      "closedAt": "2026-12-22T17:11:22Z",
      "mergedAt": "2026-12-22T17:11:22Z",
      "labels": [],
      "author": {
        "login": "thanhtrieunguyen",
        "name": "",
        "is_bot": false
      },
      "body": "﻿## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nSau nâng cấp eframe/egui 0.38.1, `ZaloGuiApp` chỉ implement `App::ui` (không có `App::logic`). Trên eframe 0.38.1, khi cửa sổ bị ẩn/minimized, eframe chạy nhánh logic-only và chỉ gọi `App::logic`; vì vậy `update_windows_close()` (xử lý tray Open, second-launch `take_show_request()`, và `CloseRequested -> CancelClose/park/minimize/quit`) không được chạy khi cửa sổ đang park vào tray hoặc minimize.\n\nHậu quả: bấm mở lại từ tray/khởi chạy lần 2 không restore được cửa sổ đã park/minimize; đóng cửa sổ đang minimize có thể thoát bất thường (`UNEXPECTED_EXIT"
    },
    {
      "number": 351,
      "title": "fix(gui): keep composer IME preedit text visible",
      "state": "CLOSED",
      "createdAt": "2026-12-22T14:35:01Z",
      "closedAt": "2026-12-23T16:00:36Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "jay23606",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #350\n\nWhile an IME preedit is active, the composer hides only the selection background. It previously also set the selection stroke to Stroke::NONE, and egui paints selected text with that stroke, so Vietnamese preedit text turned transparent until composition ended. The stroke now uses the normal text colour from visuals.widgets.noninteractive.fg_stroke. The background stays transparent. Adds a source-scan regression test asserting the preedit block keeps the background hidden, does not clear the stroke, and sets the stroke. Not compiled or run here; the root cause is moderate-confidenc"
    },
    {
      "number": 349,
      "title": "feat: AI approval outbox, P2P secret rooms, CLI, theme packages, markdown parser, perf + sync fixes",
      "state": "CLOSED",
      "createdAt": "2026-12-22T11:30:28Z",
      "closedAt": "2026-12-23T16:03:04Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nEight commits on top of `main`, split by feature, each with regression tests.\n\n- **AI safety**: approval outbox, allowlist policy, digest and prompt-injection guard (`src/ai_outbox.rs`).\n- **P2P**: secret room identity, invite flow, AEAD session, LAN transport and ciphertext queue (`src/p2p_secret.rs`).\n- **CLI**: `read`, `search`, `export`, `doctor` commands with controlled send planning (`src/cli.rs`).\n- **Theme packages**: theme bundles, workspace presets, command palette, emoji packs (`src/theme_package.rs`, `src/emoji_pack.rs`).\n- **Markdown**: document parser, LaTeX validatio"
    },
    {
      "number": 348,
      "title": "fix: review follow-ups for MCP mark-read, scheduled cancel, unread preview and hydrate index",
      "state": "MERGED",
      "createdAt": "2026-12-22T04:00:39Z",
      "closedAt": "2026-12-22T17:11:22Z",
      "mergedAt": "2026-12-22T17:11:22Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\nSửa các góp ý review còn mở của #341 và #342:\n\n- **`zalo_mark_read` lưu điểm đã đọc dù server từ chối.** `chat::send_seen_v2` trả `Ok(Value)` cả khi phản hồi có `error_code` khác 0, nên tool vẫn lưu read point và báo thành công. Nay phản hồi đi qua `Session::check_api_error` trước khi lưu. Tool cũng chỉ lấy tài khoản một lần cho cả lượt gọi (trước đây gọi `session_account` hai lần), và không gửi xác nhận khi người dùng đang chặn \"đã xem\".\n- **Hủy tin hẹn giờ đang được gửi vẫn báo \"đã hủy\".** `cancel_scheduled_message_on` xóa mọi dòng `status != 'sent'`"
    },
    {
      "number": 347,
      "title": "feat(login): classify password-login failures into fixed Vietnamese text",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:10:30Z",
      "closedAt": "2026-12-21T17:57:27Z",
      "mergedAt": "2026-12-21T17:57:27Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "The login box showed the raw error (\"Lỗi đăng nhập: login error 18060: ...\" or a reqwest chain with a URL), which users cannot act on and which may carry request details.\n\n`login_error::LoginFailure::classify` runs in the worker, where the `anyhow::Error` can still be downcast:\n- a `SessionError` code: 18060 / 18022 mean the request format or signature was refused (protocol), any other code keeps its number;\n- a reqwest connect / timeout / request error: network;\n- the `HTTP 5xx` / `HTTP 429` line of `Session::send`: server busy / rate limited;\n- anything else: unknown.\n\nThe box shows a fixed "
    },
    {
      "number": 346,
      "title": "feat(store): FTS5 accent-insensitive message search with LIKE fallback",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:10:21Z",
      "closedAt": "2026-12-21T17:57:27Z",
      "mergedAt": "2026-12-21T17:57:27Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "Message search ran a LOWER(...) LIKE '%q%' scan over every message, and \"duong\" never found \"Đường\". A messages_fts FTS5 index (tokenizer unicode61 remove_diacritics 2, đ/Đ folded to d) now backs search_messages and the free words of search_messages_advanced: every token becomes a quoted prefix term, ANDed. A miss retries the old LIKE scan, so mid-word fragments still match as before; operators, phrases and hashtags keep their LIKE filters.\n\nThe index is keyed by messages.rowid and kept in sync by INSERT/DELETE and a guarded UPDATE OF text, sender_name trigger. ensure_schema creates and backfi"
    },
    {
      "number": 345,
      "title": "feat(download): resume stalled file downloads and let users cancel them",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:10:13Z",
      "closedAt": "2026-12-21T17:57:27Z",
      "mergedAt": "2026-12-21T17:57:27Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "File downloads used the session client's 35 s total request timeout, so large files on a slow line failed part-way. A transfer coordinator (src/download.rs) now bounds idle time instead (30 s without headers or a byte), resumes up to three times only with a strong ETag and If-Range plus strict Content-Range checks, reserves the final name and its .part with create_new so no existing file is overwritten or deleted, treats disk errors as terminal and keeps signed URLs out of errors.\n\nDownloads are bound to the account and account epoch that started them: every active-account change in the worker"
    },
    {
      "number": 344,
      "title": "Contrib/ws proxy",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:10:06Z",
      "closedAt": "2026-12-21T17:57:27Z",
      "mergedAt": "2026-12-21T17:57:27Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\n\n## Kiểm tra bằng mã đã thêm (Code-Enforced Invariant)\n- [ ] Đã thêm/cập nhật rule trong `scripts/check_invariants.py`, type/clippy lint, hoặc unit/property test để agent/dev không lặp lại lỗi này\n- [ ] Thông báo lỗi khi vi phạm chỉ rõ cách sửa nguyên nhân gốc\n\n## Bằng chứng kiểm chứng (Evidence)\n<!-- Bắt buộc đính kèm output test/lint thực tế vừa chạy. Nếu sửa UI/UX, BẮT BUỘC đính kèm ảnh chụp màn hình hoặc video quay lại app chạy thật"
    },
    {
      "number": 343,
      "title": "Contrib/ws stall detect",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:09:58Z",
      "closedAt": "2026-12-21T17:57:27Z",
      "mergedAt": "2026-12-21T17:57:27Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\n\n## Kiểm tra bằng mã đã thêm (Code-Enforced Invariant)\n- [ ] Đã thêm/cập nhật rule trong `scripts/check_invariants.py`, type/clippy lint, hoặc unit/property test để agent/dev không lặp lại lỗi này\n- [ ] Thông báo lỗi khi vi phạm chỉ rõ cách sửa nguyên nhân gốc\n\n## Bằng chứng kiểm chứng (Evidence)\n<!-- Bắt buộc đính kèm output test/lint thực tế vừa chạy. Nếu sửa UI/UX, BẮT BUỘC đính kèm ảnh chụp màn hình hoặc video quay lại app chạy thật"
    },
    {
      "number": 342,
      "title": "perf(store): index hydration dedup instead of scanning every message",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:09:51Z",
      "closedAt": "2026-12-21T17:57:28Z",
      "mergedAt": "2026-12-21T17:57:28Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "Hydrating stored rows compared each row with every message already built (`iter_mut().find`), so the work grows with the square of the window: a 10 300-row window took 7.8-21.6 s on the worker.\n\n`hydrate_match::HydrateMatchIndex` keys the thread's messages by storage id, id, client id and trimmed text per direction. Each stored row only takes the candidates that could match (text candidates must be within 5 s), then applies the unchanged match rule to them in position order, so it picks the same message the linear scan picked. Messages whose id, client id or text change in a merge are re-regis"
    },
    {
      "number": 341,
      "title": "feat(mcp): unread, mark-read, send-file and scheduled-message tools",
      "state": "MERGED",
      "createdAt": "2026-12-21T16:09:36Z",
      "closedAt": "2026-12-21T17:57:27Z",
      "mergedAt": "2026-12-21T17:57:27Z",
      "labels": [],
      "author": {
        "login": "nbzezo",
        "name": "",
        "is_bot": false
      },
      "body": "New MCP tools, each with a REST route:\n\n- `zalo_list_unread` (`GET /api/v1/unread?limit=`): threads with incoming messages newer than their stored read point, newest first, with the unread count and the latest message. Only numeric read points count; ids compare numerically (length first). A thread-bound client (`--mcp --thread <id>`) gets its own thread through `MessageStore::unread_thread`, however many newer threads are unread.\n- `zalo_mark_read` (`POST /api/v1/threads/<id>/read`): sends `seenv2` for the given or latest stored server message and saves the read point.\n- `zalo_send_file` (`PO"
    },
    {
      "number": 340,
      "title": "feat(gui): upgrade eframe/egui from 0.29 to 0.38.1",
      "state": "MERGED",
      "createdAt": "2026-12-21T14:00:16Z",
      "closedAt": "2026-12-21T14:28:41Z",
      "mergedAt": "2026-12-21T14:28:41Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Upgrade GUI stack from eframe/egui 0.29.1 to 0.38.1 (with HarfBuzz/skrifa text shaping, upstream Linux IME fix, updated Panel/Popup/CornerRadius/Margin/ColorImage/App::ui APIs, and visual QA polish). Legacy 0.29 is preserved on branch \\legacy/egui-0.29\\.\n\n<!-- This is an auto-generated comment: release notes by coderabbit.ai -->\n<!-- coderabbit-ai-generated:v1 -->\n\n## Summary by CodeRabbit\n\n* **Bug Fixes**\n  * Chat scrolling now clamps its position when resynchronizing or jumping to the latest messages.\n  * The chat area and information drawer now share available space more predictably.\n* **Up"
    },
    {
      "number": 339,
      "title": "chore(deps): upgrade rsa 0.10, rusqlite 0.44, windows-sys 0.101, wasmtime 51, checkout v7",
      "state": "MERGED",
      "createdAt": "2026-12-21T10:12:34Z",
      "closedAt": "2026-12-21T10:32:50Z",
      "mergedAt": "2026-12-21T10:32:50Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Consolidates and fixes the 5 remaining open Dependabot PRs (#329, #333, #336, #337, #338) in a single clean branch so 3-OS GitHub CI can verify Linux, macOS, and Windows together.\n\n### Changes\n- **rsa `0.9.10` -> `0.10.0`** (supersedes #329; resolves Dependabot alert #4 / GHSA-c38w-74pg-36hr):\n  - Enable `pkcs1v15` feature on `rsa` and `sys_rng` feature on `getrandom 0.4`.\n  - Update `src/history_sync.rs` to use `getrandom::SysRng`, `rsa::PrivateKey`, and `rsa::PublicKey` (removing deprecated aliases and removed `rsa::rand_core::OsRng`).\n- **rusqlite `0.32` -> `0.44`** (supersedes #336):\n  - U"
    },
    {
      "number": 338,
      "title": "chore(deps): bump wasmtime from 50.0.1 to 51.0.2",
      "state": "CLOSED",
      "createdAt": "2026-12-21T09:31:11Z",
      "closedAt": "2026-12-21T10:33:07Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [wasmtime](https://github.com/bytecodealliance/wasmtime) from 50.0.1 to 51.0.2.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/bytecodealliance/wasmtime/releases\">wasmtime's releases</a>.</em></p>\n<blockquote>\n<h2>v51.0.2</h2>\n<h2>51.0.2</h2>\n<p>Released 2026-12-17.</p>\n<h3>Fixed</h3>\n<ul>\n<li>\n<p>GC on another thread misses Wasm stack roots and corrupts GC heap leading to\nhost panic\n<a href=\"https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-2fwf-9c8x-wc25\">GHSA-2fwf-9c8x-wc25</a></p>\n</li>\n<li>\n<p>Winch: <code>table.copy</c"
    },
    {
      "number": 337,
      "title": "chore(deps): bump windows-sys from 0.61.2 to 0.101.0",
      "state": "CLOSED",
      "createdAt": "2026-12-21T09:31:02Z",
      "closedAt": "2026-12-21T10:33:04Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [windows-sys](https://github.com/microsoft/windows-rs) from 0.61.2 to 0.101.0.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/microsoft/windows-rs/releases\">windows-sys's releases</a>.</em></p>\n<blockquote>\n<h2>62</h2>\n<h2>New crates in this release</h2>\n<ul>\n<li>\n<p>The <a href=\"https://crates.io/crates/windows-collections\">windows-collections</a> crate defines the Windows collection types like <code>IIterable&lt;T&gt;</code>, <code>IVector&lt;T&gt;</code>, <code>IMap&lt;K, V&gt;</code>, and so on (<a href=\"https://redirect.github.com/microsof"
    },
    {
      "number": 336,
      "title": "chore(deps): bump rusqlite from 0.32.1 to 0.44.0",
      "state": "CLOSED",
      "createdAt": "2026-12-21T09:30:58Z",
      "closedAt": "2026-12-21T10:33:00Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [rusqlite](https://github.com/rusqlite/rusqlite) from 0.32.1 to 0.44.0.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/rusqlite/rusqlite/releases\">rusqlite's releases</a>.</em></p>\n<blockquote>\n<h2>0.44.0</h2>\n<h2>What's Changed</h2>\n<ul>\n<li>Update jiff <a href=\"https://redirect.github.com/rusqlite/rusqlite/issues/1963\">#1963</a></li>\n<li>Replace SqliteMallocString::from_str by sqlite3_str_append <a href=\"https://redirect.github.com/rusqlite/rusqlite/issues/1966\">#1966</a></li>\n<li>Respect SQLITE_LIMIT_LENGTH where possible <a href=\"https://re"
    },
    {
      "number": 335,
      "title": "chore(deps): bump getrandom from 0.3.4 to 0.4.3",
      "state": "MERGED",
      "createdAt": "2026-12-21T09:30:53Z",
      "closedAt": "2026-12-21T10:03:24Z",
      "mergedAt": "2026-12-21T10:03:24Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [getrandom](https://github.com/rust-random/getrandom) from 0.3.4 to 0.4.3.\n<details>\n<summary>Changelog</summary>\n<p><em>Sourced from <a href=\"https://github.com/rust-random/getrandom/blob/master/CHANGELOG.md\">getrandom's changelog</a>.</em></p>\n<blockquote>\n<h2><a href=\"https://github.com/rust-random/getrandom/compare/v0.4.2...v0.4.3\">0.4.3</a> - 2026-06-17</h2>\n<h3>Added</h3>\n<ul>\n<li><code>wasm64-unknown-unknown</code> target support for <code>wasm_js</code> backend <a href=\"https://redirect.github.com/rust-random/getrandom/issues/848\">#848</a></li>\n</ul>\n<h3>Changed</h3>\n<ul>\n<li>Dro"
    },
    {
      "number": 334,
      "title": "chore(deps): bump the rust-minor-and-patch group with 12 updates",
      "state": "MERGED",
      "createdAt": "2026-12-21T09:30:48Z",
      "closedAt": "2026-12-21T10:03:14Z",
      "mergedAt": "2026-12-21T10:03:14Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps the rust-minor-and-patch group with 12 updates:\n\n| Package | From | To |\n| --- | --- | --- |\n| [serde](https://github.com/serde-rs/serde) | `1.0.229` | `1.0.230` |\n| [serde_json](https://github.com/serde-rs/json) | `1.0.154` | `1.0.157` |\n| [tokio](https://github.com/tokio-rs/tokio) | `1.54.0` | `1.54.2` |\n| [flate2](https://github.com/rust-lang/flate2-rs) | `1.1.10` | `1.1.11` |\n| [anyhow](https://github.com/dtolnay/anyhow) | `1.0.104` | `1.0.105` |\n| [rusty_mp3](https://github.com/Remade-With-Rust/remade_ffmpeg_rs) | `1.0.5` | `1.3.1` |\n| [chrono](https://github.com/chronotope/chrono) "
    },
    {
      "number": 333,
      "title": "ci(deps): bump actions/checkout from 4 to 7",
      "state": "CLOSED",
      "createdAt": "2026-12-21T09:30:03Z",
      "closedAt": "2026-12-21T10:32:58Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "github_actions",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [actions/checkout](https://github.com/actions/checkout) from 4 to 7.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/actions/checkout/releases\">actions/checkout's releases</a>.</em></p>\n<blockquote>\n<h2>v7.0.0</h2>\n<h2>What's Changed</h2>\n<ul>\n<li>block checking out fork pr for pull_request_target and workflow_run by <a href=\"https://github.com/aiqiaoy\"><code>@​aiqiaoy</code></a> in <a href=\"https://redirect.github.com/actions/checkout/pull/2454\">actions/checkout#2454</a></li>\n<li>Bump actions/publish-immutable-action from 0.0.3 to 0.0.4 in the "
    },
    {
      "number": 332,
      "title": "ci(deps): bump actions/download-artifact from 4 to 8",
      "state": "MERGED",
      "createdAt": "2026-12-21T09:30:00Z",
      "closedAt": "2026-12-21T10:03:02Z",
      "mergedAt": "2026-12-21T10:03:02Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "github_actions",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [actions/download-artifact](https://github.com/actions/download-artifact) from 4 to 8.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/actions/download-artifact/releases\">actions/download-artifact's releases</a>.</em></p>\n<blockquote>\n<h2>v8.0.0</h2>\n<h2>v8 - What's new</h2>\n<blockquote>\n<p>[!IMPORTANT]\nactions/download-artifact@v8 has been migrated to an ESM module. This should be transparent to the caller but forks might need to make significant changes.</p>\n</blockquote>\n<blockquote>\n<p>[!IMPORTANT]\nHash mismatches will now error by default. "
    },
    {
      "number": 331,
      "title": "ci(deps): bump actions/deploy-pages from 4 to 5",
      "state": "MERGED",
      "createdAt": "2026-12-21T09:29:55Z",
      "closedAt": "2026-12-21T10:02:57Z",
      "mergedAt": "2026-12-21T10:02:57Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "github_actions",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [actions/deploy-pages](https://github.com/actions/deploy-pages) from 4 to 5.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/actions/deploy-pages/releases\">actions/deploy-pages's releases</a>.</em></p>\n<blockquote>\n<h2>v5.0.0</h2>\n<h1>Changelog</h1>\n<ul>\n<li>Update Node.js version to 24.x <a href=\"https://github.com/salmanmkc\"><code>@​salmanmkc</code></a> (<a href=\"https://redirect.github.com/actions/deploy-pages/issues/404\">#404</a>)</li>\n<li>Add workflow file for publishing releases to immutable action package <a href=\"https://github.com/Jcamb"
    },
    {
      "number": 330,
      "title": "chore(deps): bump cookie from 0.18.2 to 0.18.4",
      "state": "MERGED",
      "createdAt": "2026-12-21T09:27:25Z",
      "closedAt": "2026-12-21T10:03:08Z",
      "mergedAt": "2026-12-21T10:03:08Z",
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [cookie](https://github.com/SergioBenitez/cookie-rs) from 0.18.2 to 0.18.4.\n<details>\n<summary>Changelog</summary>\n<p><em>Sourced from <a href=\"https://github.com/rwf2/cookie-rs/blob/0.18.4/CHANGELOG.md\">cookie's changelog</a>.</em></p>\n<blockquote>\n<h2>Version 0.18.4 (Dec 11, 2026)</h2>\n<h3>Changes and Fixes</h3>\n<ul>\n<li>\n<p><code>Cookie::parse_encoded()</code> and <code>Cookie::split_parse_encoded()</code> no longer\nparse a name that only has a cookie prefix after decoding.</p>\n<p>Browsers do not decode a cookie's name and thus only enforce a cookie\nprefix, i.e, <code>__Host-</code>, "
    },
    {
      "number": 329,
      "title": "chore(deps): bump rsa from 0.9.10 to 0.10.0",
      "state": "CLOSED",
      "createdAt": "2026-12-21T09:27:23Z",
      "closedAt": "2026-12-21T10:32:54Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [rsa](https://github.com/RustCrypto/RSA) from 0.9.10 to 0.10.0.\n<details>\n<summary>Changelog</summary>\n<p><em>Sourced from <a href=\"https://github.com/RustCrypto/RSA/blob/master/CHANGELOG.md\">rsa's changelog</a>.</em></p>\n<blockquote>\n<h2>0.10.0 (2026-11-08)</h2>\n<h3>Security</h3>\n<ul>\n<li>Replace <code>num-bigint-dig</code> with <code>crypto-bigint</code> for constant-time modular exponentiation (<a href=\"https://redirect.github.com/RustCrypto/RSA/issues/394\">#394</a>)</li>\n<li>Redact private-key components from <code>Debug</code> output (<a href=\"https://redirect.github.com/RustCrypto/"
    },
    {
      "number": 328,
      "title": "chore(deps): bump tokio from 1.54.0 to 1.54.1",
      "state": "CLOSED",
      "createdAt": "2026-12-21T09:27:23Z",
      "closedAt": "2026-12-21T10:03:18Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "dependencies",
          "color": "0366d6"
        },
        {
          "name": "rust",
          "color": "000000"
        }
      ],
      "author": {
        "login": "dependabot[bot]",
        "name": "",
        "is_bot": true
      },
      "body": "Bumps [tokio](https://github.com/tokio-rs/tokio) from 1.54.0 to 1.54.1.\n<details>\n<summary>Release notes</summary>\n<p><em>Sourced from <a href=\"https://github.com/tokio-rs/tokio/releases\">tokio's releases</a>.</em></p>\n<blockquote>\n<h2>Tokio v1.54.1</h2>\n<h1>1.54.1 (October 21st, 2026)</h1>\n<h3>Fixed</h3>\n<ul>\n<li>time: revert &quot;remove the runtime handle from timers&quot; (<a href=\"https://redirect.github.com/tokio-rs/tokio/issues/8692\">#8692</a>)</li>\n</ul>\n<p><a href=\"https://redirect.github.com/tokio-rs/tokio/issues/8692\">#8692</a>: <a href=\"https://redirect.github.com/tokio-rs/tokio/pu"
    },
    {
      "number": 325,
      "title": "refactor(storage): serialize FIFO delta writes, add delete tombstones and FTS5 search",
      "state": "CLOSED",
      "createdAt": "2026-12-19T08:43:58Z",
      "closedAt": "2026-12-23T13:31:17Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\r\n\r\nSeparates sidebar summary caching from SQLite message persistence, serializes all local storage writes/deletes through a single FIFO `storage-writer` queue, prevents deleted message/thread resurrection via SQLite tombstones, and accelerates Vietnamese message search with FTS5.\r\n\r\n### Key Changes\r\n\r\n1. **Summary-only JSON vs. SQLite Delta Persistence (`src/chat.rs`, `src/gui.rs`, `src/gui/workspace.rs`, `src/gui/modals.rs`, `src/tui.rs`)**\r\n   - Added `Thread::summary_clone` (metadata-only, zero `ChatMessage` clones on the UI thread) and `Thread::delta_clone`.\r\n   - Replaced `Work"
    },
    {
      "number": 324,
      "title": "fix(linux): disable EGL swap-wait on Wayland to prevent shutdown stall",
      "state": "MERGED",
      "createdAt": "2026-12-19T07:22:09Z",
      "closedAt": "2026-12-20T06:46:59Z",
      "mergedAt": "2026-12-20T06:46:59Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Linux Wayland (ví dụ KDE Plasma 6 / KWin), khi tắt máy hoặc đăng xuất (`plasma-shutdown`), compositor gửi `xdg_toplevel.close` (`WindowEvent::CloseRequested`) tới ứng dụng để thoát bình thường.\n\nNguyên nhân gốc:\n- `eframe::NativeOptions` mặc định bật `vsync: true` (`SwapInterval::Wait(1)`).\n- Trong `eframe 0.29.1` (`glow_integration.rs`), `gl_surface.swap_buffers(context)` được gọi **trước** khi kiểm tra `integration.should_close()`. Khi cửa sổ đang bị thu nhỏ/che khuất (occluded) hoặc đang teardown lúc tắt máy, Wayland compositor ngừng gửi `wl_s"
    },
    {
      "number": 323,
      "title": "fix(linux): exit instead of hanging when the X server connection is lost",
      "state": "MERGED",
      "createdAt": "2026-12-18T17:50:47Z",
      "closedAt": "2026-12-20T06:58:38Z",
      "mergedAt": "2026-12-20T06:58:38Z",
      "labels": [],
      "author": {
        "login": "hotamago",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Linux, khi ctdozlite chạy bằng X11 (Xorg hoặc XWayland) và bộ gõ đi qua XIM (ví dụ ibus-x11), mất kết nối X làm app treo. Mất kết nối xảy ra khi đăng xuất hoặc khi X server khởi động lại. Tiến trình không thoát và chiếm trọn một nhân CPU. Nó vẫn giữ khoá single-instance, nên mỗi lần mở sau chỉ gửi yêu cầu \"show\" cho nó rồi thoát. App không mở lại được cho tới khi giết tiến trình.\n\nStack của tiến trình treo, lấy bằng gdb:\n\n```text\n#0  _XReadEvents ()        libX11.so.6\n#1  XIfEvent ()\n#4  _XimRead ()\n#6  XDestroyIC ()\n#7–#12  ctdozlite (winit drop"
    },
    {
      "number": 322,
      "title": "feat(media): decode incoming call video natively",
      "state": "MERGED",
      "createdAt": "2026-12-18T15:23:09Z",
      "closedAt": "2026-12-20T06:57:40Z",
      "mergedAt": "2026-12-20T06:57:40Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nRebased version of #240 on current `main` (`cfa6211`). Adds native decoding and recovery for incoming call video.\n\n- Adds decode queue, receiver, and recovery integration.\n- Adds cross-platform native-video CI coverage, regression tests, and receive notes.\n\n## Validation\nCovered by the layer regression tests included in this branch.\n\n## Dependencies\nIncludes #238 and #239 commits until those merge; merge after ##321, which depends on ##320."
    },
    {
      "number": 321,
      "title": "feat(media): extract bounded video fanout",
      "state": "MERGED",
      "createdAt": "2026-12-18T15:23:06Z",
      "closedAt": "2026-12-20T06:47:31Z",
      "mergedAt": "2026-12-20T06:47:31Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nRebased version of #239 on current `main` (`cfa6211`). Extracts bounded video fanout into `ctdozlite-native-video-ingress`.\n\n- Adds per-leg bounded queues with keyframe recovery after overflow or re-enable.\n- Adds fanout regression coverage.\n\n## Validation\nCovered by the layer regression tests included in this branch.\n\n## Dependencies\nIncludes #238 commits until #238 merges; merge after ##320. The isolated layer is the diff against `codex/native-video-capture`."
    },
    {
      "number": 320,
      "title": "feat(media): extract native camera capture",
      "state": "MERGED",
      "createdAt": "2026-12-18T15:23:04Z",
      "closedAt": "2026-12-20T06:47:06Z",
      "mergedAt": "2026-12-20T06:47:06Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nRebased version of #238 on current `main` (`cfa6211`). Extracts native camera discovery and RGB capture into `ctdozlite-native-video-capture` as a reviewable layer.\n\n- Adds the native nokhwa-based helper crate with regression tests, licensing, and documentation.\n- Adds native-video CI coverage for the crate.\n\n## Validation\nCovered by the layer regression tests included in this branch.\n\n## Dependencies\nIndependent base layer; #239 and #240 build on this branch.\n\n<!-- This is an auto-generated comment: release notes by coderabbit.ai -->\n\n<!-- coderabbit-ai-generated:v1 -->\n\n## Summary"
    },
    {
      "number": 319,
      "title": "feat(call): switch webcam capture to native backend",
      "state": "CLOSED",
      "createdAt": "2026-12-18T15:18:49Z",
      "closedAt": "2026-12-23T13:31:14Z",
      "mergedAt": null,
      "labels": [
        {
          "name": "ci:full-package",
          "color": "B60205"
        }
      ],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nReplaces the FFmpeg webcam capture path with the native `nokhwa`-based helper from #241 while preserving the newer video pipeline already on `main`.\n\n- Uses `ctdozlite_native_video_capture` plus a shared `VideoSession` supervisor for camera capture and encoding.\n- Keeps `main`'s `VideoIngress`, `DecodeQueue`, `OutboundVideoQueue`, RTCP SR/NACK, TWCC/REMB, and native H.264 decoder flow.\n- Adds generation-checked GUI video mailboxes, camera failure handling, and native camera readiness/state updates.\n- Keeps FFmpeg for audio and thumbnail/transcode paths only.\n- Decouples the native "
    },
    {
      "number": 318,
      "title": "feat(gui): add :emoji shortcode suggestions in composer",
      "state": "MERGED",
      "createdAt": "2026-12-18T15:01:28Z",
      "closedAt": "2026-12-20T16:57:18Z",
      "mergedAt": "2026-12-20T16:57:18Z",
      "labels": [],
      "author": {
        "login": "thetommylong",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nComposer chưa có gợi ý emoji (`:wa` → danh sách shortcode). Người dùng phải mở picker hoặc dán Unicode thủ công.\n\nPR thêm autocomplete `:shortcode` trong ô soạn thảo:\n- Parse token chưa hoàn tất tại caret (tối thiểu 3 ký tự kể cả `:`, cho phép dính chữ trước như `Hello!:wa`, chặn `://`)\n- Lọc shortcode gemoji qua crate `emojis` 0.9, chỉ giữ glyph Twemoji pack vẽ được (`color_emoji::can_paint`)\n- Popover giống `@mention` (↑↓ / Enter·Tab / Esc), ưu tiên: mention → emoji → sticker strip → link preview\n- Chèn Unicode; Twemoji overpaint sẵn có lo phần màu\n"
    },
    {
      "number": 317,
      "title": "fix(linux): send the Wayland app_id so docks match ctdozlite.desktop",
      "state": "MERGED",
      "createdAt": "2026-12-18T12:12:18Z",
      "closedAt": "2026-12-20T06:58:03Z",
      "mergedAt": "2026-12-20T06:58:03Z",
      "labels": [],
      "author": {
        "login": "hotamago",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Linux Wayland (GNOME 50, Ubuntu 26.04), mở ctdozlite thì dock hiện thêm một icon riêng, không gắn vào icon đã ghim. Lỗi này từng được báo trong #86.\n\nNguyên nhân: cửa sổ không gửi `xdg_toplevel.set_app_id`, nên compositor không ghép được cửa sổ với `ctdozlite.desktop`.\n\n- `Cargo.toml` build `eframe` với `default-features = false` và chỉ bật `default_fonts`, `glow`. Vì vậy feature `wayland` / `x11` của egui-winit bị tắt.\n- winit vẫn có backend Wayland nhờ default feature của `glutin-winit`, nên app vẫn chạy. Nhưng `vendor/egui-winit` chỉ gọi `with"
    },
    {
      "number": 316,
      "title": "fix(linux): fix tray Open raise on X11/Wayland",
      "state": "MERGED",
      "createdAt": "2026-12-18T09:10:03Z",
      "closedAt": "2026-12-18T10:09:17Z",
      "mergedAt": "2026-12-18T10:09:17Z",
      "labels": [],
      "author": {
        "login": "thetommylong",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nSau ẩn xuống khay, bấm **Mở ctdozlite** / kích hoạt tray thường không đưa cửa sổ lên.\n\n- **X11:** `Visible(true)` để visibility ở `YesWait`, nên `Focus` cùng batch bị winit bỏ qua.\n- **Wayland:** `focus_window` là no-op; `RequestUserAttention` tự xin token xdg_activation nhưng dễ bị Plasma FSP từ chối. Token đúng đến từ SNI `ProvideXdgActivationToken` (ksni) và phải gọi `xdg_activation_v1.activate(token, surface)` trên surface đang sống.\n\nSửa: helper `window_activate` (Visible + unminimize + `WindowLevel::Normal` + Focus, retry vài frame); tray bắt to"
    },
    {
      "number": 313,
      "title": "feat(linux): show cached avatar on OS chat notifications",
      "state": "MERGED",
      "createdAt": "2026-12-17T04:11:59Z",
      "closedAt": "2026-12-18T10:20:38Z",
      "mergedAt": "2026-12-18T10:20:38Z",
      "labels": [],
      "author": {
        "login": "thetommylong",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\nLinux OS chat banners (`notify-send`) luôn dùng icon generic / không gắn face thread: daemon nhận `-i` nhưng client không truyền path avatar đã cache (`avt_*` / legacy `ava_*.png`) và không brand app name. Sửa root: resolve path từ media cache → `notify-send -i`, brand `-a ctdozlite`, fallback: `$APPDIR` PNG khi chạy AppImage, không thì theme icon `ctdozlite` (không dùng `-n`/`--app-icon` vì libnotify cũ từ chối flag này). macOS vẫn tex"
    },
    {
      "number": 312,
      "title": "fix(ui): send Linux desktop banners from the app so GNOME groups them",
      "state": "MERGED",
      "createdAt": "2026-12-16T09:14:32Z",
      "closedAt": "2026-12-20T09:34:34Z",
      "mergedAt": "2026-12-20T09:34:34Z",
      "labels": [],
      "author": {
        "login": "bangpham9706",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt (What)\n\nThông báo trên Linux trước đây **không gom nhóm**: trong bảng thông báo GNOME, mỗi thông báo là một nguồn riêng, không có biểu tượng ứng dụng. PR này đưa thông báo chat lẫn thông báo cập nhật về **một thẻ `ctdozlite` duy nhất**.\n\n## Nguyên nhân gốc (Why)\n\nMỗi thông báo spawn một tiến trình `notify-send` riêng. GNOME định danh nguồn theo `${pid}${app_name}`, nên mỗi tiến trình thành một nhóm. Khi thêm hint `desktop-entry` để định danh, GNOME lại **xoá nguồn ngay khi tiến trình gửi rời bus** (`_onNameVanished` trong `notificationDaemon.js`) — mà `notify-send` thoát ngay lập tứ"
    },
    {
      "number": 311,
      "title": "fix(ui): follow OS light/dark for the system theme on Linux",
      "state": "MERGED",
      "createdAt": "2026-12-16T09:14:29Z",
      "closedAt": "2026-12-20T06:51:05Z",
      "mergedAt": "2026-12-20T06:51:04Z",
      "labels": [],
      "author": {
        "login": "bangpham9706",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nChế độ giao diện **\"Hệ thống\"** trên Linux luôn mở ở **Tối**, kể cả khi desktop đang ở chế độ Sáng — nó không hề theo hệ điều hành.\n\nNguyên nhân gốc nằm ở `resolve_dark_mode` trong `src/gui.rs`: trên mọi nền tảng không phải Windows, nhánh `\"system\"` kết thúc bằng một hằng `true` (Tối). Lý do là **winit không bao giờ báo theme cho cửa sổ trên Linux** — X11 trả `None`, Wayland chỉ phản chiếu theme do ứng dụng tự yêu cầu, và không có sự kiện `ThemeChanged`. Vì vậy `egui` không có `system_theme`, và giá trị dự phòng `true` biến \"Hệ thống\" thành \"Tối\" vĩnh"
    },
    {
      "number": 308,
      "title": "perf,fix(ui,worker): fix chat text selection/copy and optimize sidebar search, LRU, worker I/O & ThinLTO",
      "state": "CLOSED",
      "createdAt": "2026-12-15T18:27:18Z",
      "closedAt": "2026-12-23T13:31:19Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "NguyenThoaizippro",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Lý do\n\nPR này giải quyết triệt để lỗi **không thể bôi đen chọn chữ để copy trong khung chat & ô nhập liệu**, đồng thời tối ưu hàng loạt điểm nghẽn nóng trên UI thread, RAM/VRAM, worker Tokio, SQLite và bản build release — tuân thủ 100% guardrails (`R1`–`R12`, thậm chí giảm 1 bộ đếm `Instant::now()` của `R7`).\n\n---\n\n## 1. Sửa triệt để lỗi không bôi đen chọn chữ để copy được\n\n1. **Màu bôi đen (`visuals.selection.bg_fill`) trùng màu bong bóng gửi đi (`src/gui/theme.rs`):**\n   - Trước đây `selection.bg_fill = self.bg_selected` (`#1F344D` Dark / `#E5F1FF` Light) trùng hệt `bubble_out_b"
    },
    {
      "number": 307,
      "title": "feat(pin): add local-only Ghim tab, restore pinned message banner & fix server pin sync",
      "state": "CLOSED",
      "createdAt": "2026-12-15T13:56:32Z",
      "closedAt": "2026-12-23T16:03:01Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "NguyenThoaizippro",
        "name": "",
        "is_bot": false
      },
      "body": "## Vì sao nên thêm tính năng này vào `ctdozlite`?\n\nTrong quá trình dùng `ctdozlite` làm việc hằng ngày, hệ thống **Ghim** hiện đang gặp 3 điểm hạn chế rõ rệt mà PR này giải quyết triệt để:\n\n1. **Tab \"Ghim\" riêng trên máy (không giới hạn & không ảnh hưởng Zalo gốc):**\n   - Tài khoản Zalo thường bị giới hạn chỉ ghim được tối đa 5 hội thoại, và mọi thao tác ghim đều đồng bộ lên điện thoại.\n   - Người dùng PC/macOS thường cần truy cập nhanh 10–20 nhóm/đồng nghiệp/khách hàng đang làm việc mà không muốn làm rối danh sách ghim gốc trên điện thoại.\n   - Tab **Ghim** riêng lưu hoàn toàn cục bộ (`local_"
    },
    {
      "number": 300,
      "title": "chore(skills): add verify-updater-formal TLA+ model and rollback-failure backup regression test",
      "state": "MERGED",
      "createdAt": "2026-12-14T17:15:37Z",
      "closedAt": "2026-12-14T17:39:17Z",
      "mergedAt": "2026-12-14T17:39:17Z",
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Add `.cursor/skills/verify-updater-formal/` (`SKILL.md`, `model/PortableUpdater.tla`, `PortableUpdater.cfg`, `PortableUpdater.view.mjs`) modeling the portable self-update transaction in `src/updater.rs` (confirmed unchanged from `751da28` to `f8c797f`).\n- Add `tests/updater_regressions.rs::deferred_portable_rollback_failure_retains_backup` closing the untested gap where `Drop for PreparedInstall` must preserve backup files if retry rollback fails.\n\n## Verification\n- **Live TLC Positive Proof (`PortableUpdater.tla` via `/statechart`):** `TLA_PASS_EXIT=0` — `31 states generated, 16 "
    },
    {
      "number": 299,
      "title": "chore(skills): add verify-ctdozlite live CLI, HTTP API, and MCP verification skill",
      "state": "MERGED",
      "createdAt": "2026-12-14T17:14:59Z",
      "closedAt": "2026-12-14T17:39:09Z",
      "mergedAt": "2026-12-14T17:39:09Z",
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Add `.cursor/skills/verify-ctdozlite/` (`SKILL.md`, 5 feature specs under `features/`, and stdlib verification runner `scripts/verify_ctdozlite.py`) to reproducibly test compiled `ctdozlite` binaries end-to-end.\n\n## Live Verification (`v0.1.8-beta` on `f8c797f`)\n- Built `ctdozlite.exe` (`cargo build --locked -j 1 --bin ctdozlite`) and executed `verify_ctdozlite.py all`:\n  - `cli_proof.json`: `--version` -> `ctdozlite v0.1.8-beta` (exit `0`), `--print-data-dir` matched isolated `--data-dir` (exit `0`), `--api-port --api-only` without `CTDOZLITE_API_TOKEN` failed closed (exit `1`).\n"
    },
    {
      "number": 298,
      "title": "docs(standards): prune redundant standards prose to verified compact AGENTS.md",
      "state": "MERGED",
      "createdAt": "2026-12-14T17:14:18Z",
      "closedAt": "2026-12-14T17:38:44Z",
      "mergedAt": "2026-12-14T17:38:43Z",
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Prune AGENTS.md + 9 redundant docs/standards/*.md files (total $origBytes bytes on main @ \f8c797f) down to a single concise **$newBytes-byte** AGENTS.md referencing scripts/check_invariants.py (R1-R8) and core safety/testing guardrails.\n- Update dangling references to removed docs/standards/*.md files in src/store.rs, docs/README.md, and docs/adr/0004-pure-rust-sync-v2-crypto.md.\n\n## Empirical Basis & Verification\n- Reuses unchanged 2026-12-11 3x3 blinded ablation (\n=9 across Condition A/B/C scored in two reversed passes by cross-vendor judge): compact single-file AGENTS.md outper"
    },
    {
      "number": 297,
      "title": "chore(cleanup): remove stale lint suppressions, dead helpers, and restating comments",
      "state": "MERGED",
      "createdAt": "2026-12-14T17:13:49Z",
      "closedAt": "2026-12-14T17:37:50Z",
      "mergedAt": "2026-12-14T17:37:50Z",
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Remove stale `#![allow(...)]` / `#[allow(...)]` suppressions (`src/main.rs`, `src/media.rs`, `src/os_notify.rs`, `src/gui.rs`, `src/gui/messages.rs`, `src/gui/workspace.rs`, `src/zproto_host.rs`), unexercised dead helpers/variants, and restating `//` line comments across `src/` and `crates/native-video-ingress/`.\n- Lower the `MAX_REGULAR_COMMENTS` ratchet in `scripts/check_invariants.py` from `1430` to `1238` (exact count on this branch; note `src/image_print.rs` adds 0 regular `//` comments).\n\n## Verification\n- `python -B scripts/check_invariants.py`: **PASS** (`R1–R8`, `R6 <= 12"
    },
    {
      "number": 296,
      "title": "fix(chat,store,sync): unify canonical group thread IDs and migrate duplicate g<gid> rows (#287)",
      "state": "MERGED",
      "createdAt": "2026-12-14T17:07:48Z",
      "closedAt": "2026-12-14T17:36:41Z",
      "mergedAt": "2026-12-14T17:36:41Z",
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "Closes #287\n\n## Root Cause\nPhone Sync V2 (`src/sync_proto.rs`), V1 backup, and `ZNoiseIdMap` normalized group conversations as `g<gid>`, whereas existing sidebar thread loading (`load_groups`), message extraction, and SQLite (`threads` / `messages`) stored bare numeric `<gid>` (`is_group = 1`). When Sync V2 / backup compared `t.id == thread_id`, it missed the existing `<gid>` thread and inserted duplicate `g<gid>` threads across `threads`, `messages`, and UI lists. Seventeen ad-hoc `format!(\"g{...}\")` call sites had drifted across 6 files.\n\n## Fix\n- **Single Canonical Boundary (`src/chat.rs`):"
    },
    {
      "number": 295,
      "title": "fix(sync): recover Sync V2 WS reconnects and deduplicate 502 errors",
      "state": "MERGED",
      "createdAt": "2026-12-14T16:31:47Z",
      "closedAt": "2026-12-15T02:59:37Z",
      "mergedAt": "2026-12-15T02:59:37Z",
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nKhắc phục 2 nhóm lỗi thực tế khi đồng bộ lịch sử tin nhắn Sync V2 trên tài khoản nhiều hội thoại (~500 hội thoại / ~13.5k+ tin nhắn), ghi nhận từ giao diện GUI và `sync_debug.log`:\n\n### 1. Ngắt WebSocket giữa phiên đồng bộ & fallback HTTP `cmd 12888` trả về nginx `404 Not Found` HTML\n- **Bằng chứng log / GUI**:\n  - Banner GUI: `⚠️ Đồng bộ chưa hoàn tất (Kết nối WebSocket bị ngắt trong quá trình đồng bộ.) Đã lưu 13544 tin từ điện thoại (507 hội thoại, phát hiện 493 hội thoại). · 1 cảnh báo (vd. V2 WS & HTTP cmd 12888 đều thất bại: HTTP 404 Not Found fr"
    },
    {
      "number": 294,
      "title": "chore(invariants): auto-discover GUI/domain/crate modules and add R9-R11 ratchets",
      "state": "MERGED",
      "createdAt": "2026-12-14T16:13:55Z",
      "closedAt": "2026-12-14T17:34:56Z",
      "mergedAt": "2026-12-14T17:34:56Z",
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Auto-discover all GUI files (src/gui/**/*.rs — 14 files, up from 9 hardcoded), strict non-GUI modules (all src/*.rs outside explicit allowlist), and crate sources (crates/*/src/**/*.rs, 85 files total) in scripts/check_invariants.py.\n- Add three new structural invariants and ratchets calibrated to main (\f8c797f):\n  - R9:no-hardcoded-zalo-hosts — require new Zalo service host literals to resolve through src/endpoints.rs (legacy file counts ratcheted cleanly).\n  - R10:lint-suppression-ratchet — prevent unreviewed growth of #![allow(...)] / #[allow(...)] attributes across src/ and cr"
    },
    {
      "number": 293,
      "title": "fix(ui): win32 dwm",
      "state": "MERGED",
      "createdAt": "2026-12-14T15:09:34Z",
      "closedAt": "2026-12-20T09:35:01Z",
      "mergedAt": "2026-12-20T09:35:01Z",
      "labels": [
        {
          "name": "ci:full-package",
          "color": "B60205"
        }
      ],
      "author": {
        "login": "khonloi",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\r\n- **Không hỗ trợ hiệu ứng cửa sổ (window animation) & Snap trên Windows 11:** `win32_frameless` trước đây xóa `WS_CAPTION | WS_THICKFRAME` khỏi `GWL_STYLE` (và chặn trong `WM_STYLECHANGING`), đồng thời `toggle_maximize` / `handle_frameless_resize` tự gọi `SetWindowPos` thay vì `ShowWindow(SW_MAXIMIZE / SW_RESTORE)` và `WM_NCHITTEST`.\r\n  - **Khắc phục:** Tách `SubclassKind::Main` và `SubclassKind::Popup` trong `src/gui.rs`; giữ `WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU` cho cửa sổ chính, bật `DWMWA_WINDOW_CORNER_PREFERE"
    },
    {
      "number": 292,
      "title": "fix(ui): keep line breaks in plain-text message bubbles",
      "state": "MERGED",
      "createdAt": "2026-12-14T04:00:47Z",
      "closedAt": "2026-12-15T02:52:55Z",
      "mergedAt": "2026-12-15T02:52:55Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #291\n\n## Tóm tắt & Nguyên nhân gốc (Root Cause)\n- **Lỗi:** tin nhắn nhiều dòng (copy/paste, Shift+Enter, hoặc nhận từ điện thoại) hiển thị dồn thành một dòng trong bong bóng chat.\n- **Nguyên nhân gốc:** `sanitize_message_markers` (`src/gui/messages.rs`) chạy trên đường render tin văn bản thường và dùng `split_whitespace().join(\" \")`, nên mọi `\\n` bị đổi thành dấu cách. Ngoài ra dòng trống được vẽ bằng một label rỗng cao 0px, nên khoảng cách giữa các đoạn cũng mất.\n- **Cách sửa:**\n  - Thay marker/token sticker ngay tại chỗ bằng `split_inclusive(char::is_whitespace)`, giữ nguyên ký tự phân"
    },
    {
      "number": 290,
      "title": "fix(ui): send Linux desktop banners from the app so GNOME groups them",
      "state": "CLOSED",
      "createdAt": "2026-12-14T03:36:01Z",
      "closedAt": "2026-12-16T09:06:55Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "bangpham9706",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt (What)\n\nThông báo trên Linux trước đây **không gom nhóm**: trong bảng thông báo GNOME, mỗi thông báo là một nguồn riêng, không có biểu tượng ứng dụng. PR này đưa thông báo chat lẫn thông báo cập nhật về **một thẻ `ctdozlite` duy nhất**.\n\n## Nguyên nhân gốc (Why)\n\nMỗi thông báo spawn một tiến trình `notify-send` riêng. GNOME định danh nguồn theo `${pid}${app_name}`, nên mỗi tiến trình thành một nhóm. Khi thêm hint `desktop-entry` để định danh, GNOME lại **xoá nguồn ngay khi tiến trình gửi rời bus** (`_onNameVanished` trong `notificationDaemon.js`) — mà `notify-send` thoát ngay lập tứ"
    },
    {
      "number": 289,
      "title": "fix(ui): follow OS light/dark for the system theme on Linux",
      "state": "CLOSED",
      "createdAt": "2026-12-14T01:06:17Z",
      "closedAt": "2026-12-16T09:06:56Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "bangpham9706",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nChế độ giao diện **\"Hệ thống\"** trên Linux luôn mở ở **Tối**, kể cả khi desktop đang ở chế độ Sáng — nó không hề theo hệ điều hành.\n\nNguyên nhân gốc nằm ở `resolve_dark_mode` trong `src/gui.rs`: trên mọi nền tảng không phải Windows, nhánh `\"system\"` kết thúc bằng một hằng `true` (Tối). Lý do là **winit không bao giờ báo theme cho cửa sổ trên Linux** — X11 trả `None`, Wayland chỉ phản chiếu theme do ứng dụng tự yêu cầu, và không có sự kiện `ThemeChanged`. Vì vậy `egui` không có `system_theme`, và giá trị dự phòng `true` biến \"Hệ thống\" thành \"Tối\" vĩnh"
    },
    {
      "number": 284,
      "title": "feat(ui): add Zalo-style drive picker modal for storage relocation",
      "state": "CLOSED",
      "createdAt": "2026-12-12T18:12:31Z",
      "closedAt": "2026-12-16T07:58:21Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "thanhtrieunguyen",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Replace the direct folder picker and synchronous UI-thread copy for Settings > Quản lý dữ liệu (`Thay đổi vị trí`) with a Zalo-style \"Chuyển Dữ liệu Zalo sang ổ đĩa khác\" modal.\n- Enumerate fixed/removable drives with volume labels and free space on Windows (`DriveInfo`, `list_drives`), defaulting to `<drive>:\\ZaloData`, while keeping a \"Chọn thư mục khác…\" fallback (also used on Linux/macOS).\n- Add off-thread preflight checks (same/nested path rejection, symlink/alias subtree rejection, free space + 5% safety margin, SHA-256 identical file detection) and two-phase off-thread executi"
    },
    {
      "number": 283,
      "title": "fix(ui): run settings folder pickers off the UI thread",
      "state": "MERGED",
      "createdAt": "2026-12-12T18:02:07Z",
      "closedAt": "2026-12-15T02:44:33Z",
      "mergedAt": "2026-12-15T02:44:32Z",
      "labels": [],
      "author": {
        "login": "thanhtrieunguyen",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Replace the synchronous PowerShell `FolderBrowserDialog` call in Settings pickers on Windows with the existing Win32 `SHBrowseForFolderW` helper (`win::browse_for_folder`).\n- Move the Settings download directory, storage root, and history import file/folder pickers off the egui UI thread onto a background thread returning `GuiEvent::SettingsPathPicked`.\n- Bind picker results to `(uin, account_epoch)` and guard against concurrent duplicate dialogs with `settings_pick_in_flight`.\n\n## Why\n- Spawning PowerShell synchronously on the UI thread froze the entire GUI window while PowerShell s"
    },
    {
      "number": 282,
      "title": "fix(ui): zoom the image viewer 25% per mouse-wheel notch",
      "state": "CLOSED",
      "createdAt": "2026-12-11T10:03:58Z",
      "closedAt": "2026-12-16T12:18:34Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## Lỗi\nCuộn chuột một nấc trong trình xem ảnh làm ảnh phóng quá sâu.\n\n## Nguyên nhân\nSau frame có sự kiện wheel, `raw_scroll_delta` về 0 nên code chuyển sang đọc `smooth_scroll_delta`. egui rải chính nấc cuộn đó qua nhiều frame tiếp theo, và mỗi frame lại nhân zoom ×1.15, nên một nấc thành nhiều bước.\n\n## Sửa\n- Chỉ đọc `raw_scroll_delta`; mỗi nấc (`line_scroll_speed` điểm) đổi zoom ±25%, giống nút +/- trên toolbar, giới hạn 25%–800%.\n- Delta nhỏ của trackpad được cộng dồn tới đủ một nấc.\n- Zoom vẫn neo theo vị trí con trỏ như trước.\n- Logic tách thành `image_viewer_wheel_zoom`, có test trong `"
    },
    {
      "number": 280,
      "title": "feat(ui): photo album mosaic with save-all, fix viewer shaking",
      "state": "MERGED",
      "createdAt": "2026-12-11T05:57:38Z",
      "closedAt": "2026-12-17T14:08:00Z",
      "mergedAt": "2026-12-17T14:07:59Z",
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## What\r\n- Photo albums render as a mosaic: wider rows on top, square tiles below, one header with the photo count and a \"Tải tất cả\" button.\r\n- Albums of 10+ photos use the full bubble width in 4 columns and collapse to 4 rows; the last tile shows \"+N\" and expands the album. \"Thu gọn\" sits in the header and under the grid.\r\n- \"Tải tất cả\" saves every photo, original resolution when Zalo sent one, into a new folder `<download_dir>/<chat name> <YYYY-MM-DD HH-MM-SS>` (` (2)` when that name is taken); photos without a URL count as failed. The toast's \"Mở thư mục\" opens that folder and reports whe"
    },
    {
      "number": 276,
      "title": "fix(ui): move sidebar search and history import off the UI thread",
      "state": "CLOSED",
      "createdAt": "2026-12-08T12:25:02Z",
      "closedAt": "2026-12-16T13:39:30Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Move two SQLite paths that stalled the egui UI thread onto background threads (INV-3):\n  - sidebar search;\n  - history import (settings).\n- Commit SQLite-file imports every 500 rows instead of once per file.\n\n## Why\nMeasured on `main` (release build, 200k-message DB):\n\n| Path | Cost | Effect |\n| :--- | :--- | :--- |\n| Sidebar search, query of 2+ chars | 26–96 ms scan | Ran **every frame**: `thread_list_cache` only covers queries under 2 chars. Typing in search stuttered. |\n| History import (settings) | seconds | Window froze for the whole import. Its single transaction also held the "
    },
    {
      "number": 275,
      "title": "fix(media): save user downloads to configured download_dir",
      "state": "MERGED",
      "createdAt": "2026-12-08T08:48:19Z",
      "closedAt": "2026-12-10T18:36:35Z",
      "mergedAt": "2026-12-10T18:36:35Z",
      "labels": [],
      "author": {
        "login": "thanhtrieunguyen",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Save user-initiated attachment downloads, photo/video saves, backup media saves, and cached video saves to `settings.download_dir`.\n- Resolve and open the same directory from Settings (\"Mở thư mục\"), showing an error toast if the path points to a file or cannot be created.\n- Move cached video saving in `VideoPlayerModal` off the UI thread into the worker with filename sanitization and unique file naming.\n- Fix the toast \"Mở thư mục\" button on Windows so Explorer selects files whose paths contain spaces instead of falling back to Documents.\n- Add 13 regression tests in `tests/download"
    },
    {
      "number": 274,
      "title": "feat(sync): pure-Rust Phone Sync V2 (crypto, state machine, protocol & V1 hardening)",
      "state": "MERGED",
      "createdAt": "2026-12-08T03:11:22Z",
      "closedAt": "2026-12-12T04:30:21Z",
      "mergedAt": "2026-12-12T04:30:21Z",
      "labels": [],
      "author": {
        "login": "Keinamvy",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Implement pure-Rust **Phone Sync V2** end-to-end (X25519 + XEdDSA + PCG32/ChaCha20 AAD + HKDF-SHA256 + ChaCha20-Poly1305) with zero external `libzproto_wasm_bg` binary requirement (`wasmtime` moved behind opt-in `wasm-zproto` feature).\n- Add pure IO-free `Ho1Y` / `1y5R` Sync V2 protobuf decoder and normalizer (`src/sync_proto.rs`), typed session state machine with Idle/Active resume timers (`src/sync_state.rs`), WS `590/591/592` `reqId`-keyed ACK waiters (`src/socket.rs`), and complete `SyncControlEventV2` routing across both WS and `lp_control` (`src/chat.rs`, `src/call.rs`, `src/gu"
    },
    {
      "number": 273,
      "title": "fix(macos): support Cmd+V and NSImage pasteboard for clipboard image paste",
      "state": "MERGED",
      "createdAt": "2026-12-08T03:00:51Z",
      "closedAt": "2026-12-12T04:25:29Z",
      "mergedAt": "2026-12-12T04:25:29Z",
      "labels": [],
      "author": {
        "login": "NguyenThoaizippro",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Fix macOS clipboard image paste shortcut detection in `egui_paste_event_triggered` (`src/gui/messages.rs`): check `modifiers.command || modifiers.ctrl || modifiers.mac_cmd` instead of only `modifiers.ctrl`, since macOS `Cmd+V` sets `command`/`mac_cmd` rather than `ctrl` when `egui-winit` falls through on non-text clipboard contents.\n- Improve macOS `read_clipboard_image_to_png` to use AppKit `NSImage.initWithPasteboard` → `NSBitmapImageRep` → PNG via JXA, supporting screenshots and non-PNG clipboard image formats (TIFF, JPEG, etc.) reliably.\n- Add unit test `clipboard_paste_trigge"
    },
    {
      "number": 272,
      "title": "chore(release): prepare ctdozlite v0.1.6",
      "state": "MERGED",
      "createdAt": "2026-12-07T18:19:48Z",
      "closedAt": "2026-12-07T18:19:52Z",
      "mergedAt": "2026-12-07T18:19:52Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## Release `ctdozlite v0.1.6`\n\nPrepares release metadata and changelog for **v0.1.6**:\n- Bump package version `0.1.5` -> `0.1.6` in `Cargo.toml` and `Cargo.lock`\n- Add `## [0.1.6] - 2026-12-08` section in `CHANGELOG.md` (with release highlights since `v0.1.5`, PR #271 bug fixes for #215–#218/#245, contributor credits, and explicit note that Zalo temporary CDN images older than 14 days expire with HTTP `404` unless cached locally, restored from Desktop backup, or fetched via zCloud)\n- Update `README.md` (`Có gì mới trong v0.1.6`) and `docs/README.md` link\n\n### Verification\n- `python scripts/che"
    },
    {
      "number": 271,
      "title": "fix(ui,media,startup): resolve issues #215, #216, #217, #218, #245",
      "state": "MERGED",
      "createdAt": "2026-12-07T17:52:10Z",
      "closedAt": "2026-12-07T18:17:06Z",
      "mergedAt": "2026-12-07T18:17:06Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nFixes five reported Windows/GUI/media/startup bugs in one verified batch:\n- **#215** (`bug: thanh tiến trình cập nhật`): Remove animated spinner overlay colliding with percentage text on progress bars.\n- **#216** (`bug: lỗi icon cửa sổ`): Remove the protruding left accent bar in toast notifications and avoid duplicate green dot when toast text already begins with an icon.\n- **#217** (`bug: ảnh không load được trên bản mới`): Fix ffmpeg pipe deadlock and semaphore leaks, enforce safe URL + JXL key canonicalization on HD requests, add retry/failure states to the image viewer modal, and t"
    },
    {
      "number": 270,
      "title": "fix(gui): keep the chat view still when rows merge above it",
      "state": "MERGED",
      "createdAt": "2026-12-07T16:15:40Z",
      "closedAt": "2026-12-15T03:16:31Z",
      "mergedAt": "2026-12-15T03:16:31Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTier 2 (bugfix). On start, the open chat jumps far up and then snaps back to the bottom, even with no new messages.\n\n- Cause: when a merge reaches the open chat, `chat_render_window` grows by every row the merge adds (`src/gui.rs`, `merge_thread_into` path), including rows older than anything drawn.\n- On start the WebSocket queue replay and the SQLite hydration add about 1550 rows to a busy group in about 25 batches. Each batch grows the content above the viewport. egui lays out that frame at the old offset, then `compute_chat_scroll_resync` snaps it "
    },
    {
      "number": 269,
      "title": "fix(mute): align mute snapshot and control sync with Zalo PC",
      "state": "MERGED",
      "createdAt": "2026-12-07T15:33:09Z",
      "closedAt": "2026-12-10T18:36:28Z",
      "mergedAt": "2026-12-10T18:36:28Z",
      "labels": [],
      "author": {
        "login": "thanhtrieunguyen",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nConversations muted in Official Zalo PC were showing as unmuted in ctdozlite because mute snapshot and control parsing diverged from Official Zalo PC (`Zalo-26.11.20`):\n\n- `parse_mute_entry` in `src/unread.rs` dropped any `/api/social/profile/getmute` entry whose `muteMode` was not `0` or `1`, and treated `muteMode == 0` as unmuted. Official Zalo PC (`Yf.setMutedConversations`) treats every entry in `chatEntries` and `groupChatEntries` as muted regardless of `muteMode`.\n- Timed mute expiry in `src/unread.rs` preferred `startTime` even when `startTime == 0`, which caused active time"
    },
    {
      "number": 268,
      "title": "fix(ui): close account races and chat interaction regressions",
      "state": "CLOSED",
      "createdAt": "2026-12-07T15:17:19Z",
      "closedAt": "2026-12-16T13:39:26Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Trinity030-dev",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\nNgăn chat, forward, sticker, voice, attachment và lịch gửi dùng sai tài khoản khi session thay đổi. Giữ nháp và phần attachment chưa gửi qua A → B → A; giữ nội dung sửa lịch riêng. Sửa gửi trùng khi lưu chỉnh sửa, chuyển tiếp vị trí, zoom bản đồ và thư mục tải về.\n\nNhánh dựa trên `main@97f6707`; giữ nguyên các commit và bản sửa đã xác minh trước đó.\n\n## Why\n\n- Công việc async có thể chờ mutex/metadata/upload rồi dùng session mới hoặc trả kết quả vào GUI tài khoản khác. Nội dung forward cũ cũng có thể tồn tại sau khi chuyển tài khoản.\n- Xóa nháp trước khi worker nhận lệnh, đọc draft lỗ"
    },
    {
      "number": 264,
      "title": "fix(chat): show stored group history hidden after a restart",
      "state": "MERGED",
      "createdAt": "2026-12-06T14:04:51Z",
      "closedAt": "2026-12-15T03:09:24Z",
      "mergedAt": "2026-12-15T03:09:24Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTier 2 (bugfix). **Redesigned on 2026-12-12.** The earlier version filtered `get-last-msgs` rows at poll time. It is replaced by a simpler rule on the display side: an open thread holds one unbroken run of the newest stored history.\n\n**Symptom:** after a restart, a real group jumped from tonight's messages straight to messages 5 days old. The 1428 messages in between were in SQLite but never shown.\n\n**Cause:**\n- `poll_new_messages` sends `get-last-msgs` with each group keyed `\"<id>_1\": \"1\"`. For one group the server answered with a 5-day-old block, an"
    },
    {
      "number": 262,
      "title": "Feature/mcp server",
      "state": "CLOSED",
      "createdAt": "2026-12-05T13:53:25Z",
      "closedAt": "2026-12-16T12:05:56Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "$ python3 scripts/check_invariants.py\n[PASS] R1 Panic-free GUI (.unwrap/.expect)\n[PASS] R2 Safe dynamic .clamp(min, max)\n[PASS] R3 Layer boundaries (non-GUI -> GUI)\n[PASS] R4 No UI sleep & no HACK/WORKAROUND comments\n[PASS] R5 Session/data & git tracking hygiene\n[PASS] R6 Regular comment ratchet (<= 1430)\n[PASS] R7 Manual GUI timer ratchet (<= 31)\n[PASS] R8 Custom popup on Windows (no PowerShell notify)\n\nAll repository invariants satisfied (0 violations).\n\n$ CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo test --lib -j 1 property_invariants\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignore"
    },
    {
      "number": 260,
      "title": "feat(ui): implement 2-way synced priority and other inbox",
      "state": "MERGED",
      "createdAt": "2026-12-05T03:29:28Z",
      "closedAt": "2026-12-07T13:32:19Z",
      "mergedAt": "2026-12-07T13:32:19Z",
      "labels": [],
      "author": {
        "login": "thanhtrieunguyen",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Implement 2-way synced **Priority / Other** (\"Ưu tiên / Khác\") inbox splitting (`split_priority_inbox`) matching official Zalo PC/Mobile behavior:\n  - Sync `archived_chat_status` via `GET {wpa_chat}/api/setting/me` (`cmd 12113`) and `GET {wpa_chat}/api/setting/update` (`cmd 12033`, `archivedChatStatus: 0|1`).\n  - Sync archived conversation membership via `GET {label}/api/archivedchat/list` (`cmd 12076`) and `POST {label}/api/archivedchat/update` (`cmd 12077`, `actionType`: `0` = move to Other, `1` = move to Priority).\n  - Add `ThreadFilter::Other` (\"Khác\" tab with `1..99+` unread bad"
    },
    {
      "number": 259,
      "title": "fix(chat,gui): strip file-size suffix before resolving attachment extensions and preview",
      "state": "MERGED",
      "createdAt": "2026-12-04T18:52:18Z",
      "closedAt": "2026-12-06T17:57:18Z",
      "mergedAt": "2026-12-06T17:57:18Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## Nguyên nhân\n- Khi gửi tập tin (`send_attachment_in_layout`), `link_title` bị ghép thêm dung lượng (vd `4B-Trees2.ppt (1.4 MB)`, `Flight Booking CTA Preference Test Report.pdf (183.1 KB)`).\n- `resolve_attachment_file_name` không tách hậu tố ` (<size>)` và các hàm tách đuôi file (`classify_attachment`, `previewable_ext`, `render_doc_card`, `WorkerCmd::FetchDocPreview`, `render_doc_viewer_modal`) đều cắt theo dấu `.` cuối cùng, khiến đuôi bị parse nhầm thành `4 mb)` / `1 kb)` → mất nút **Xem trước**, sai icon/subtitle, và khi bấm lưu dễ giữ nhầm tên kèm dung lượng.\n\n## Thay đổi\n- Thêm `strip_t"
    },
    {
      "number": 258,
      "title": "fix(ui): insert IME commits that come without a preedit on Linux",
      "state": "MERGED",
      "createdAt": "2026-12-04T11:53:36Z",
      "closedAt": "2026-12-04T18:20:34Z",
      "mergedAt": "2026-12-04T18:20:34Z",
      "labels": [],
      "author": {
        "login": "nguyenphivn",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Linux, gõ tiếng Việt bằng Ngó Sen (chế độ mặc định) thì mất hết chữ có dấu, chỉ còn chữ không dấu (ngosen/ngosen#1154). Ngó Sen cho chữ đi thẳng vào app như phím thường, rồi gửi Backspace và commit chữ có dấu (`thw` → `ư`), không có preedit.\n\n`TextEdit` của egui 0.29 chỉ chèn commit nếu con trỏ còn ở chỗ nó ghi lại khi composition bắt đầu, tức lúc nhận `Enabled` hoặc `Preedit` (`text_edit/builder.rs`). Bản vá egui-winit trên Linux bỏ qua `Enabled`, nên khi không có preedit thì vị trí đó cũ và commit bị bỏ.\n\nSửa: trong nhánh `Commit` của `vendor/e"
    },
    {
      "number": 257,
      "title": "fix(ui): resolve five GUI UX bugs reported on Windows",
      "state": "CLOSED",
      "createdAt": "2026-12-04T07:19:19Z",
      "closedAt": "2026-12-16T12:05:59Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "teexiii",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nFixes five GUI bugs reported on Windows (one commit each):\n- Vietnamese accents (é, ặ…) drawn detached or missing\n- Chat header keeps \"Đã gửi lời mời / Chờ đồng ý\" after the friend request was accepted\n- File cards: no download progress, no \"open folder\", every click saves a `name (1).ext` duplicate\n- App does not start with Windows; reopening the app only raises the first account window when two accounts run\n- `@mention` suggestions in groups can only be picked with the mouse (Tab/arrows ignored)\n\n## Why\nRoot causes (Tóm tắt & Nguyên nhân gốc):\n- **Font**: bundled Be Vietnam Pro cover"
    },
    {
      "number": 256,
      "title": "Fix startup after an administrator install on Windows",
      "state": "MERGED",
      "createdAt": "2026-12-04T06:56:31Z",
      "closedAt": "2026-12-06T17:57:43Z",
      "mergedAt": "2026-12-06T17:57:43Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nWindows now falls back to %LOCALAPPDATA%\\Programs\\ctdozlite when its default data folder is unwritable. It saves that location for later launches. If existing app data is present, a dialog shows both paths and offers **Copy data**, **Start fresh**, and **Do not ask again**.\n\n## Why\nThe administrator installer starts the app in C:\\Program Files\\ctdozlite. When a standard user opens the shortcut, the startup write check can fail before the GUI appears. Previously, affected users had to manually supply a writable --data-dir to launch normally.\n\n## How\nUse a per-user storage setting and ke"
    },
    {
      "number": 255,
      "title": "feat(chat): import Zalo Desktop backups",
      "state": "MERGED",
      "createdAt": "2026-12-04T06:12:54Z",
      "closedAt": "2026-12-07T14:41:15Z",
      "mergedAt": "2026-12-07T14:41:15Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Rebase #96 onto current `main` and restore import for Zalo Desktop V2 `.zl.zip` exports, including matching media.\n\n## Why\n- Let users restore exported conversations and attachments into their existing account history.\n- Related to #251, which tracks recovery from native ZaloData directories.\n\n## How\n- Use the signed-in account’s existing database path and preserve the upstream Sync V2 repair.\n- Verify the encrypted archive before merging records and media in a single SQLite transaction.\n- Preserve original wire identities for restored messages and use the current attachment renderin"
    },
    {
      "number": 254,
      "title": "fix(media,gui): stream attachment I/O, bound sync decompression, and deduplicate clipboard paste (#229, #220)",
      "state": "MERGED",
      "createdAt": "2026-12-03T13:52:41Z",
      "closedAt": "2026-12-03T13:58:15Z",
      "mergedAt": "2026-12-03T13:58:15Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nAddresses two Wave 1 stability & memory issues on `main` (post-`#249`):\n\n- **Fixes #229 — Bounded streaming I/O & sync decompression:**\n  - `src/storage_manager.rs`: extract `create_unique_file_atomic()` (shared by `write_unique_file_atomic()`).\n  - `src/gui/worker.rs`: replace `resp.bytes().await` in `download_attachment_with_original_name` and `save_media_to_downloads` with `stream_response_to_unique_file()` (bounded 4-chunk channel -> `BufWriter`, O(1) RAM, automatic cleanup of partial file on stream/disk error).\n  - `src/chat.rs`: replace full-file `std::fs::read()` in `send_att"
    },
    {
      "number": 253,
      "title": "feat(chat): hiển thị bản đồ trong tin nhắn gửi vị trí.",
      "state": "MERGED",
      "createdAt": "2026-12-03T06:42:28Z",
      "closedAt": "2026-12-07T12:42:16Z",
      "mergedAt": "2026-12-07T12:42:16Z",
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "- Add src/location.rs with WGS-84 validation, O(n) wire/text location parsing (NFC/NFD Vietnamese coordinates, geo: URI, Google Maps/OSM links), Web Mercator tile projection, centered RGBA stitching, and cookieless OSM tile client with bounded reads and atomic disk cache\n- Centralize OSM and Google Maps base URLs in src/endpoints.rs\n- Persist and hydrate structured and legacy text location messages via SQLite raw_json without schema changes\n- Fetch and stitch map tiles off the UI thread via WorkerCmd::FetchMapPreview and render inline map cards, interactive MapViewerModal (zoom/pan), and conte"
    },
    {
      "number": 249,
      "title": "fix(media): bound Office preview ZIP decompression",
      "state": "MERGED",
      "createdAt": "2026-12-01T13:55:15Z",
      "closedAt": "2026-12-03T13:37:31Z",
      "mergedAt": "2026-12-03T13:37:31Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\n- Giới hạn bản xem trước Office ở 16 MiB mỗi mục ZIP và 32 MiB tổng. Khi vượt ngưỡng, GUI hiển thị `File quá lớn để xem trước`.\n\n## Why\n\n- Giới hạn tải xuống áp dụng cho tệp nén. Bản xem trước cần giới hạn riêng cho dữ liệu đã giải nén.\n\n## How\n\n- Kiểm tra kích thước khai báo và giới hạn số byte đọc từ luồng ZIP. Kiểm tra bảng tính trước Calamine, kể cả ZIP mang đuôi `.xls`.\n- Thêm kiểm thử biên, mục ZIP hỏng, bảng tính hợp lệ và luồng hiển thị lỗi trên GUI.\n\n## Verification\n\n- [x] `cargo test --locked doc_preview` đạt 11 kiểm thử.\n- [x] `cargo test --locked` đạt 126 kiểm thử trên Win"
    },
    {
      "number": 248,
      "title": "Fix/load older messages history",
      "state": "MERGED",
      "createdAt": "2026-12-01T13:22:10Z",
      "closedAt": "2026-12-04T17:47:18Z",
      "mergedAt": "2026-12-04T17:47:18Z",
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\n\n## Kiểm tra bằng mã đã thêm (Code-Enforced Invariant)\n- [x] Đã thêm/cập nhật rule trong `scripts/check_invariants.py`, type/clippy lint, hoặc unit/property test để agent/dev không lặp lại lỗi này\n- [x] Thông báo lỗi khi vi phạm chỉ rõ cách sửa nguyên nhân gốc\n\n## Bằng chứng kiểm chứng (Evidence)\n<!-- Bắt buộc đính kèm output test/lint thực tế vừa chạy. Nếu sửa UI/UX, BẮT BUỘC đính kèm ảnh chụp màn hình hoặc video quay lại app chạy thật"
    },
    {
      "number": 247,
      "title": "Feature/minimize to tray",
      "state": "MERGED",
      "createdAt": "2026-12-01T12:54:59Z",
      "closedAt": "2026-12-04T17:47:58Z",
      "mergedAt": "2026-12-04T17:47:58Z",
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\n\n## Kiểm tra bằng mã đã thêm (Code-Enforced Invariant)\n- [x] Đã thêm/cập nhật rule trong `scripts/check_invariants.py`, type/clippy lint, hoặc unit/property test để agent/dev không lặp lại lỗi này\n- [x] Thông báo lỗi khi vi phạm chỉ rõ cách sửa nguyên nhân gốc\n\n## Bằng chứng kiểm chứng (Evidence)\n<!-- Bắt buộc đính kèm output test/lint thực tế vừa chạy. Nếu sửa UI/UX, BẮT BUỘC đính kèm ảnh chụp màn hình hoặc video quay lại app chạy thật"
    },
    {
      "number": 243,
      "title": "fix(update): replace the AppImage file, not its FUSE mount",
      "state": "MERGED",
      "createdAt": "2026-11-30T23:35:00Z",
      "closedAt": "2026-12-04T18:07:14Z",
      "mergedAt": "2026-12-04T18:07:14Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nOn Linux, in-app update from an AppImage install fails. KDE shows *\"For security reasons, launching executables is not allowed in this context.\"*\n\nRoot cause: inside an AppImage, `std::env::current_exe()` resolves to the read-only FUSE mount (`/tmp/.mount_*/usr/bin/ctdozlite`). `install_release(.., Portable(exe_path), ..)` cannot create its staging file there. `apply_github_release_update` then falls back to saving the AppImage to `~/Downloads` and running `xdg-open` on it, which KDE refuses to launch.\n\nFix: on Linux, when `$APPIMAGE` is set, use it a"
    },
    {
      "number": 242,
      "title": "chore(release): prepare ctdozlite v0.1.5",
      "state": "MERGED",
      "createdAt": "2026-11-30T18:40:47Z",
      "closedAt": "2026-11-30T18:44:27Z",
      "mergedAt": "2026-11-30T18:44:27Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Tái cấu trúc GUI, TUI, đồng bộ, tài khoản, lưu trữ và cập nhật.\n- Chuẩn bị version 0.1.5, README, Changelog và ghi chú phát hành lấy từ Changelog.\n\n## Why\n- Gom thay đổi đã rà vào một bản phát hành và giữ ghi chú đúng phiên bản.\n\n## How\n- Bắt buộc SHA-256 cho updater và token cho REST/MCP HTTP.\n- Giữ quy trình đóng gói Windows, Linux và macOS cùng `SHA256SUMS.txt` và `latest.json`.\n- [ADR ghi chú phát hành](docs/adr/0003-changelog-policy.md) và [ADR đồng bộ](docs/adr/0001-history-sync.md).\n\n## Verification\n- [x] Kiểm tra repository invariants và `git diff --check`.\n- [ ] Test Rust Wi"
    },
    {
      "number": 241,
      "title": "feat(call): integrate native video capture and playback",
      "state": "CLOSED",
      "createdAt": "2026-11-30T17:55:38Z",
      "closedAt": "2026-12-16T12:06:03Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Integrate native camera capture, encoding, and incoming video playback for calls.\n- Replace FFmpeg-based webcam capture and remove placeholder H.264 frames.\n\n## Why\n- Enable native video calling without an FFmpeg webcam dependency.\n\n## How\n- Connect native capture and codec components to the call worker and bounded GUI frame mailbox.\n- Handle camera failures and session changes without blocking the UI.\n- Includes earlier changes from #225, #237, #238, #239, and #240. Review in that order before this PR; its diff will shrink as dependencies merge.\n\n## Verification\n- Application and na"
    },
    {
      "number": 240,
      "title": "feat(media): decode incoming call video natively",
      "state": "CLOSED",
      "createdAt": "2026-11-30T14:47:24Z",
      "closedAt": "2026-12-16T12:06:06Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nfeat(media): decode incoming call video natively as a reviewable layer from #184.\n\n## Dependencies\nMerge after #239. This PR includes the earlier stack commits until its dependencies merge. Review the isolated layer in https://github.com/Leoaxo098/ctdozlite/pull/5.\n\n## Validation\nWindows: 22 ingress crate tests and all eight invariants passed. Outgoing camera capture and local preview still use FFmpeg. Live direct, relay and group calls remain unverified. Linux and macOS verification of this exact head remains pending.\n- Current revision checks: [Native video CI](https://github.com/"
    },
    {
      "number": 239,
      "title": "feat(media): extract bounded video fanout",
      "state": "CLOSED",
      "createdAt": "2026-11-30T14:47:22Z",
      "closedAt": "2026-12-16T12:06:10Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nfeat(media): extract bounded video fanout as a reviewable layer from #184.\n\n## Dependencies\nMerge after #238. This PR includes the earlier stack commits until its dependencies merge. Review the isolated layer in https://github.com/Leoaxo098/ctdozlite/pull/4.\n\n## Validation\nWindows: 15 ingress crate tests and all eight invariants passed. Linux and macOS verification of this exact head remains pending.\n- Current revision checks: [Native video CI](https://github.com/ctdoteam1110/ctdozlite/actions/runs/46610231972) and [Application CI](https://github.com/ctdoteam1110/ctdozlite/actions/r"
    },
    {
      "number": 238,
      "title": "feat(media): extract native camera capture",
      "state": "CLOSED",
      "createdAt": "2026-11-30T14:47:19Z",
      "closedAt": "2026-12-16T12:06:13Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nfeat(media): extract native camera capture as a reviewable layer from #184.\n\n## Dependencies\nMerge after #237. This PR includes the earlier stack commits until its dependencies merge. Review the isolated layer in https://github.com/Leoaxo098/ctdozlite/pull/3.\n\n## Validation\nWindows: 14 capture tests and all eight invariants passed. Physical camera testing remains outstanding. Linux and macOS verification of this exact head remains pending.\n- Current revision checks: [Native video CI](https://github.com/ctdoteam1110/ctdozlite/actions/runs/46610233351) and [Application CI](https://git"
    },
    {
      "number": 237,
      "title": "feat(media): extract bounded video ingress",
      "state": "MERGED",
      "createdAt": "2026-11-30T14:47:17Z",
      "closedAt": "2026-12-07T12:42:24Z",
      "mergedAt": "2026-12-07T12:42:24Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\nfeat(media): extract bounded video ingress as a reviewable layer from #184.\n\n## Dependencies\nMerge after #225. This PR includes the earlier stack commits until its dependencies merge. Review the isolated layer in https://github.com/Leoaxo098/ctdozlite/pull/1.\n\n## Validation\nWindows: 12 ingress tests and all eight invariants passed. Linux and macOS verification of this exact head remains pending.\n- Current revision checks: [Native video CI](https://github.com/ctdoteam1110/ctdozlite/actions/runs/46610232762) and [Application CI](https://github.com/ctdoteam1110/ctdozlite/actions/runs/4"
    },
    {
      "number": 228,
      "title": "fix(ui): hide Windows tray window strip",
      "state": "MERGED",
      "createdAt": "2026-11-29T07:01:41Z",
      "closedAt": "2026-11-29T08:58:33Z",
      "mergedAt": "2026-11-29T08:58:33Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Hide the classic minimized window strip when ctdozlite closes to the Windows tray.\n\n## Why\nWindows draws a small title bar on the desktop for the minimized tool window. Tray mode should leave only the notification-area icon.\n\n## How\nSet an empty Win32 window region before parking, then clear it before restoring the original placement. The parked window stays eligible for repaint events.\n\n## Verification\n- [x] Repository invariants and Git diff checks.\n- [x] Windows x64 v0.1.4 release build with the same one-file fix.\n- [x] Windows smoke test confirmed an empty parked region, an activ"
    },
    {
      "number": 227,
      "title": "fix(ui): allow one GUI instance per data folder on Windows",
      "state": "CLOSED",
      "createdAt": "2026-11-28T19:10:50Z",
      "closedAt": "2026-11-29T14:06:09Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "DPhngNam",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #226\n\n## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nTrên Windows, `src/single_instance.rs` là no-op ngoài Unix, nên mỗi lần mở exe tạo thêm một tiến trình GUI dùng chung thư mục dữ liệu. PR này thêm cơ chế chặn mở trùng trên Windows, theo cùng ý tưởng với #182 (Linux/macOS):\n\n- Khóa `ctdozlite.lock` bằng `share_mode(0)`. Lần mở thứ hai nhận `ERROR_SHARING_VIOLATION` khi tiến trình đầu đang giữ file.\n- Tiến trình đầu tạo một named auto-reset event `Local\\ctdozlite-show-<hash>`, với hash FNV-1a của đường dẫn canonical. Lần mở thứ hai đặt event này để đưa cửa sổ đang chạy lên trước, rồi thoát."
    },
    {
      "number": 225,
      "title": "feat(video): add native H.264 codec",
      "state": "MERGED",
      "createdAt": "2026-11-28T16:05:29Z",
      "closedAt": "2026-12-04T17:46:49Z",
      "mergedAt": "2026-12-04T17:46:49Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n- Add a source-linked OpenH264 codec crate as the first reviewable native video layer.\n- Keep codec regression tests in the crate's `tests/` directory and include license notices.\n- Add Linux, Windows, and macOS codec CI.\n\n## Validation\n- Codec CI passed on Linux, Windows, and macOS 15.\n- The upstream Linux application test suite passed on the previous revision.\n- Current revision checks: [Native video CI](https://github.com/ctdoteam1110/ctdozlite/actions/runs/46610232577) and [Application CI](https://github.com/ctdoteam1110/ctdozlite/actions/runs/46610232460).\n\nThis is the first PR"
    },
    {
      "number": 213,
      "title": "feat(ui): add Windows close-to-tray mode",
      "state": "CLOSED",
      "createdAt": "2026-11-27T13:21:24Z",
      "closedAt": "2026-11-27T16:58:00Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Add a default-off Windows setting to close the window to the notification area.\n- Keep message delivery running and show native alerts using the existing mute and sound preferences.\n- Restore the same window from the tray or an incoming call and retain an explicit full-quit action.\n\n## Why\nWindows users can receive messages without keeping the chat workspace on screen.\n\n## How\nThe Windows window minimizes as a tool window so it can still process events outside the taskbar. While parked, the app skips workspace layout and animation. Recent live messages use the existing unread and dup"
    },
    {
      "number": 212,
      "title": "fix(ui): prevent chat scroll jumps when photos load",
      "state": "CLOSED",
      "createdAt": "2026-11-26T11:10:25Z",
      "closedAt": "2026-11-27T16:58:10Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nKhi ảnh tải xong hoặc bị loại khỏi cache, kích thước bubble thay đổi. egui tính lại vị trí cuộn, khiến tin nhắn nhảy lên xuống.\n\nPR giữ khung ảnh cố định tối đa 280 × 150 pt trong các trạng thái đang tải, đã tải và hết hạn. Ảnh được căn giữa và giữ nguyên tỉ lệ.\n\nLiên quan [#206](https://github.com/ctdoteam1110/ctdozlite/issues/206), xử lý phần giao diện bị giật khi tải ảnh.\n\n## Kiểm tra bằng mã đã thêm (Code-Enforced Invariant)\n\n- [x] Thêm unit test egui kiểm tra kích thước bubble, vị trí tin tiếp theo và offset cuộn khi texture thay đổi, cả ở cuối c"
    },
    {
      "number": 210,
      "title": "Feature/custom macos - Sửa lại giao diện trên macos, theo style macos. Fix lỗi khi double click vào tin nhắn để reply bị lỗi not responding",
      "state": "CLOSED",
      "createdAt": "2026-11-25T05:52:33Z",
      "closedAt": "2026-12-07T14:27:12Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "duchai196",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n<!-- Mô tả ngắn gọn lỗi/tính năng và nguyên nhân gốc. KHÔNG dùng comment HACK/WORKAROUND để biện minh trong code. -->\n\n## Kiểm tra bằng mã đã thêm (Code-Enforced Invariant)\n- [ ] Đã thêm/cập nhật rule trong `scripts/check_invariants.py`, type/clippy lint, hoặc unit/property test để agent/dev không lặp lại lỗi này\n- [ ] Thông báo lỗi khi vi phạm chỉ rõ cách sửa nguyên nhân gốc\n\n## Bằng chứng kiểm chứng (Evidence)\n<!-- Bắt buộc đính kèm output test/lint thực tế vừa chạy. Nếu sửa UI/UX, BẮT BUỘC đính kèm ảnh chụp màn hình hoặc video quay lại app chạy thật"
    },
    {
      "number": 209,
      "title": "fix(ui): stop double-click-to-reply from deadlocking the GUI",
      "state": "CLOSED",
      "createdAt": "2026-11-24T16:16:21Z",
      "closedAt": "2026-11-27T13:23:59Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nDouble-clicking a message bubble freezes the app for good: the window keeps its last frame, ignores input, and KDE shows \"not responding\". Reproduced on v0.1.3, Linux (KDE Plasma, Wayland).\n\nCause: the double-click-to-reply check in `render_chat_bubble` (`src/gui/messages.rs`, two copies) calls `ui.ctx().layer_id_at(p)` **inside** a `ui.input(|i| ...)` closure. `Context::input` holds the context's `RwLock` (write) for the whole closure, and `layer_id_at` takes the same lock again (read). `parking_lot::RwLock` is not reentrant, so the UI thread waits o"
    },
    {
      "number": 208,
      "title": "fix(ui): show the corner popup only on Windows",
      "state": "MERGED",
      "createdAt": "2026-11-24T14:25:36Z",
      "closedAt": "2026-11-27T13:23:08Z",
      "mergedAt": "2026-11-27T13:23:08Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nOn Linux Wayland (seen on KDE Plasma), the app lags badly after launch while incoming messages arrive. Turning off `enable_notifications` removes the lag.\n\nCause: for each new incoming message, the GUI does two things on Linux and macOS:\n1. Posts an OS banner through `os_notify::notify_chat_batch` (`src/gui.rs`, gated `not(windows)` by R8).\n2. Opens the corner popup (`show_viewport_immediate` in `src/gui/modals.rs`). It requests a repaint every 40 ms for 6.5 s.\n\nThe popup was added for Windows, where R8 forbids the PowerShell banner. On Linux and macO"
    },
    {
      "number": 207,
      "title": "fix(ui): quit on close under Wayland instead of hiding to tray",
      "state": "MERGED",
      "createdAt": "2026-11-24T14:25:33Z",
      "closedAt": "2026-11-27T13:23:21Z",
      "mergedAt": "2026-11-27T13:23:20Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## Tóm tắt & Nguyên nhân gốc (Root Cause)\n\nOn Linux Wayland (seen on KDE Plasma), the close button does nothing since the tray icon landed (#166). The window stays open, and the only ways to quit are Ctrl+Q or \"Thoát\" in the tray menu.\n\nCause: with a tray host online, closing sends `CancelClose` and then `Visible(false)`. winit cannot hide a window on Wayland, so `set_visible` is a no-op there (winit 0.30.13, `platform_impl/linux/wayland/window/mod.rs`: \"Not possible on Wayland\"). The close is cancelled and the window stays visible.\n\nChange: `hides_to_tray()` returns `false` when `WAYLAND_DISP"
    },
    {
      "number": 194,
      "title": "fix(chat): show poll votes as notices, not \"[Hình ảnh]\"",
      "state": "CLOSED",
      "createdAt": "2026-11-20T09:45:47Z",
      "closedAt": "2026-11-22T15:49:54Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Group poll events (`msgType: \"group.poll\"`, votes and creation) show as centred one-line notices, e.g. \"Lan tham gia cuộc bình chọn: …\", instead of empty \"[Hình ảnh]\" bubbles.\n- Rows saved by older builds are repaired when the thread cache loads, and when the server sends the message again.\n\n## Why\n- A vote carries no text and an empty `href`/`thumb`, so the parser's last fallback labelled it \"[Hình ảnh]\". In a group with an active poll, every vote showed up as a fake photo.\n\n## How\n- `poll_notice_text` builds the notice from the localized template Zalo sends in `content.params.msg.v"
    },
    {
      "number": 193,
      "title": "feat(gui): show group polls as cards and vote from the app",
      "state": "MERGED",
      "createdAt": "2026-11-20T09:30:49Z",
      "closedAt": "2026-11-22T15:49:48Z",
      "mergedAt": "2026-11-22T15:49:48Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- A group poll now shows as a card under the poll's newest message: question, options, vote counts, and voter names (hidden for anonymous polls).\n- You can vote or change your vote from the card. Closed, expired and \"hide results until voted\" polls follow the same rules as Zalo Web.\n- Poll vote/create events show as one-line notices instead of \"[Hình ảnh]\". These are the first two commits (`6ce705d`, `dd79d2b`, from `fix/poll-vote-notice`, reviewed separately in #194; merge that first). The card builds on their parsing.\n\n## Why\n- In groups with an active poll, the app showed votes as e"
    },
    {
      "number": 192,
      "title": "fix(gui): hold media's final size while thumbnails load",
      "state": "CLOSED",
      "createdAt": "2026-11-20T08:08:35Z",
      "closedAt": "2026-11-27T16:58:03Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## Problem\n\nOpening a chat with many photos or videos made the message list jump. Rows waiting for a thumbnail drew a small placeholder and grew when it loaded, pushing every row below. A temporary per-row height log on a real account counted 83 rows changing height while loading: videos (99 → 264 px), image-file previews (144 → 406), link preview thumbnails (~155 → ~347), stickers (38 → 136), plus single photos (fixed 280×150 placeholder → up to 360×340).\n\n## Change\n\n- `ChatMessage::media_size` keeps the size Zalo declares in `content.params`: `width`/`height` for photos, `video_width`/`video"
    },
    {
      "number": 191,
      "title": "fix(chat): classify audio attachments by extension",
      "state": "MERGED",
      "createdAt": "2026-11-19T13:22:45Z",
      "closedAt": "2026-11-22T15:48:36Z",
      "mergedAt": "2026-11-22T15:48:36Z",
      "labels": [],
      "author": {
        "login": "NamGTitm",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Preserve the attachment extension so audio files with opaque URLs reach the existing audio card.\n\n## Why\n- `fileExt` was lost when the message had no title and its URL had no extension. Duration then led to video classification, or otherwise left the audio card without an extension to classify.\n\n## How\n- Reuse the existing filename resolver to build a filename from the opaque URL and append `fileExt`.\n- Treat duration as a video hint only when no file extension exists.\n- Share the existing video-extension check between parsing and the attachment card.\n\n## Verification\n- [x] cargo fmt"
    },
    {
      "number": 190,
      "title": "fix(chat): send the quoted message's real owner and ids in replies",
      "state": "MERGED",
      "createdAt": "2026-11-19T09:04:45Z",
      "closedAt": "2026-11-22T15:48:29Z",
      "mergedAt": "2026-11-22T15:48:29Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## Problem\n\nA reply sent from the desktop client shows on the phone as a plain message, with no link to the message it replies to. Seen in groups when replying to another member.\n\n## Cause\n\n`send_quote_message_with_client_id` filled the quote fields from the wrong data:\n\n- `qmsgOwner` came from `ChatMessage::sender`. For group rows from live pushes, that field is the display name, so groups always sent `\"0\"`.\n- `qmsgId` came from `ChatMessage::id`, which can hold the `cliMsgId` (`re-notes/35_exact_message_identity.md`).\n- `qmsgCliId` was the quoted message's timestamp, not its `cliMsgId`.\n\nThe"
    },
    {
      "number": 189,
      "title": "feat(gui): draw emoji in colour with Twemoji",
      "state": "MERGED",
      "createdAt": "2026-11-19T08:56:39Z",
      "closedAt": "2026-11-22T15:49:37Z",
      "mergedAt": "2026-11-22T15:49:37Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "Stacked on #188 (bundled Noto Emoji); this PR includes that commit. Merge #188 first, or review only the last commit.\n\n## Problem\n\negui only draws single-colour font glyphs, so emoji in messages showed in the text colour, unlike Zalo on the phone.\n\n## Change\n\n`src/gui/color_emoji.rs`: after each frame's UI, `ColorEmoji::paint`:\n\n1. Scans the text shapes in every layer for emoji sequences.\n2. Collapses those glyph quads in a copy of the galley.\n3. Paints the matching Twemoji image on top.\n\nThe text itself is unchanged, so wrapping, selection and copy keep working. One pass covers bubbles, the s"
    },
    {
      "number": 188,
      "title": "fix(gui): bundle Noto Emoji so newer emoji stop drawing as boxes",
      "state": "CLOSED",
      "createdAt": "2026-11-19T08:21:46Z",
      "closedAt": "2026-11-22T15:49:42Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## Problem\n\nSome emoji in messages draw as `◻`:\n\n- egui 0.29 ships a Noto Emoji subset that stops around Unicode 8, so 🤣 (Unicode 9), 🫠 and about a thousand others have no glyph.\n- egui has no glyph for the U+FE0F variation selector, so \"❤️\" sent from a phone ends in a `◻`.\n\n## Change\n\n- Bundle `src/assets/fonts/NotoEmoji-Regular.ttf` (848 KB), with its OFL licence.\n  - Source: google/fonts `ofl/notoemoji/NotoEmoji[wght].ttf`, v3.002.\n  - Reduced to a single Regular (400) weight; layout tables dropped because egui does no shaping.\n- `use_bundled_emoji_font` puts it in place of egui's `NotoEmoj"
    },
    {
      "number": 187,
      "title": "fix(chat): send seen receipts whenever a thread is read",
      "state": "CLOSED",
      "createdAt": "2026-11-19T02:54:48Z",
      "closedAt": "2026-12-03T12:55:07Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## Summary\n\nAfter a conversation was read in the desktop client, the phone kept showing it as unread.\n\nTwo client-side causes:\n\n1. **Receipts were sent from only one place.** A seen receipt (`seenv2`) was sent only when the thread was clicked in the sidebar.\n   - A new message arriving in the open, focused thread moved only the local read point. It did that only when `collect_fresh_incoming_unread` accepted the message, which it often does not.\n   - Refocusing the window on the open thread also moved only the local read point.\n2. **The receipt named the wrong ids.**\n   - `gmi` and `cmi` were b"
    },
    {
      "number": 184,
      "title": "Native call video without FFmpeg on v0.1.3",
      "state": "CLOSED",
      "createdAt": "2026-11-18T10:05:30Z",
      "closedAt": "2026-11-29T07:15:26Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\nReplace FFmpeg in the call-video path with native camera capture and bundled OpenH264. Rebase the work from #129 onto upstream main at `cde5c7c` and resolve the review findings against the newer account, history, and call implementations.\n\n## Why\n\nCalls should capture, encode, and display video without requiring an FFmpeg executable or a runtime codec download. The rebased code must also keep account switches, delayed calls, and history deletion safe.\n\n## How\n\n- Preserve upstream Sync v2, photo albums, optional attachment previews, and account-scoped history.\n- Keep delayed call answe"
    },
    {
      "number": 182,
      "title": "fix(gui): allow one GUI instance per data folder",
      "state": "MERGED",
      "createdAt": "2026-11-18T07:32:00Z",
      "closedAt": "2026-11-27T13:23:32Z",
      "mergedAt": "2026-11-27T13:23:32Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- A second `--gui` launch for the same data folder now brings the running window to the front and exits 0, instead of starting another process.\n\n## Why\n- Opening the app while a copy was already running started a second process: two windows (or two tray icons), two WebSocket logins on one account, and sync confusion. Seen on Linux after reinstalling the `.deb`, when the old process kept running from the deleted binary.\n\n## How\n- New `src/single_instance.rs`: a non-blocking `flock(LOCK_EX | LOCK_NB)` on `ctdozlite.lock` in the data folder, taken before eframe starts.\n- The first instanc"
    },
    {
      "number": 181,
      "title": "perf(gui): lay out only chat rows near the viewport",
      "state": "CLOSED",
      "createdAt": "2026-11-18T03:23:30Z",
      "closedAt": "2026-12-03T12:55:02Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nThe chat view lays out only the message rows near the visible area. Rows farther away are replaced by spacers of their measured height, so scrolling and loading older history stay smooth in large conversations.\n\n## Why\nEvery frame re-laid out every loaded bubble (markdown, link and photo cards), even far off-screen; \"Tải thêm tin nhắn cũ\" keeps growing that set. Measured with a release build on a ~600-message conversation (\"Cloud của tôi\") after loading older history: ~11.7 ms per frame for the chat area alone, 33 of 391 frames over 16 ms, and a 247 ms frame when older messages were ap"
    },
    {
      "number": 180,
      "title": "feat(gui): add bundled Open Sans as a font choice",
      "state": "MERGED",
      "createdAt": "2026-11-18T03:23:27Z",
      "closedAt": "2026-11-22T15:48:57Z",
      "mergedAt": "2026-11-22T15:48:56Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nAdds \"Open Sans\" to Cài đặt → Giao diện → font. Open Sans (the face Telegram Desktop uses) is bundled, Regular + SemiBold, so it looks the same on every machine. The default stays Be Vietnam Pro.\n\n## Why\nUsers asked for a lighter, wider reading font like Telegram's; the existing alternatives (Segoe UI, Arial, Tahoma) are read from the system and missing on most Linux installs.\n\n## How\n- `src/assets/fonts/OpenSans-Regular.ttf`, `OpenSans-SemiBold.ttf` and `OpenSans-OFL.txt`, taken unmodified from https://github.com/googlefonts/opensans (`fonts/ttf/`), SIL Open Font License 1.1 — same ha"
    },
    {
      "number": 179,
      "title": "feat(gui): show attachments as uploading bubbles right after sending",
      "state": "CLOSED",
      "createdAt": "2026-11-18T02:53:39Z",
      "closedAt": "2026-12-03T12:54:59Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nQueued files and photos appear in the conversation as soon as Enter is pressed, as outgoing placeholder bubbles (thumbnail or file icon, name, image size) marked \"Đang chờ gửi…\" then \"Đang tải lên…\" with a spinner. Each placeholder is replaced by the real message when its upload finishes; a failed upload keeps its bubble with the error and a \"Bỏ qua\" button.\n\n## Why\nAfter Enter the composer cleared but the chat showed nothing until every upload finished, so it looked as if nothing was being sent, especially for large files or several photos.\n\n## How\n- `WorkerCmd::SendAttachments` now c"
    },
    {
      "number": 178,
      "title": "fix(gui): make \"Khởi động Zalo khi mở máy\" register the app on Linux",
      "state": "CLOSED",
      "createdAt": "2026-11-18T02:32:23Z",
      "closedAt": "2026-12-03T12:54:56Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\"Khởi động Zalo khi mở máy\" now registers ctdozlite as a login item on Linux, and removes it when switched off.\n\n## Why\nThe toggle only stored `autostart_on_boot` in `app_settings.json`; nothing created a login item, so the app never started with the OS even though the setting defaults to on.\n\n## How\n- New `src/autostart.rs`: on Linux writes or removes `$XDG_CONFIG_HOME/autostart/ctdozlite.desktop` (default `~/.config/autostart`, empty/relative override ignored) with `Exec=\"<current exe>\" --gui`; the exec path is quoted/escaped per the Desktop Entry spec.\n- Applied off the UI thread (I"
    },
    {
      "number": 177,
      "title": "feat(gui): browse a conversation's photos in the image viewer",
      "state": "MERGED",
      "createdAt": "2026-11-18T02:18:28Z",
      "closedAt": "2026-11-22T15:51:18Z",
      "mergedAt": "2026-11-22T15:51:17Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nThe image viewer can browse every photo of the open conversation instead of only the one that was clicked:\n- prev/next arrow buttons on the stage and Left/Right keys;\n- a \"3 / 12\" counter and a thumbnail strip (up to 11 photos around the current one, square-cropped, click to jump);\n- a floating close button on the stage (the toolbar close button and Esc still work).\n\n## Why\nWith several photos in a chat the user had to close the viewer and click each photo again.\n\n## How\n- `ImageViewerModal` gains `gallery: Vec<GalleryPhoto>` and `gallery_index`. On its first frame the viewer builds th"
    },
    {
      "number": 176,
      "title": "fix(notify): keep the new-message popup content inside the window",
      "state": "MERGED",
      "createdAt": "2026-11-18T02:18:25Z",
      "closedAt": "2026-11-22T15:48:50Z",
      "mergedAt": "2026-11-22T15:48:50Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nThe new-message corner popup keeps all its content inside the window: the preview is capped at two lines (ending in \"…\"), the sender/group name stays on one line, and the window is sized for that content.\n\n## Why\nThe popup is a fixed-size native window (148 px). A preview that wrapped to three lines pushed the quick-reply input and \"Gửi\" button past the bottom edge, so they were cut off (seen on Linux with long group names and messages).\n\n## How\n- `gui/modals.rs`: sender name rendered with `Label::truncate()` (pixel-width, one line); preview rendered from a `LayoutJob` with `wrap.max_r"
    },
    {
      "number": 175,
      "title": "fix(notify): do not re-announce reactions that happened before startup",
      "state": "CLOSED",
      "createdAt": "2026-11-17T15:51:33Z",
      "closedAt": "2026-11-22T15:50:08Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nReactions that happened before the app started no longer raise an OS banner or a reaction unread count when the app is reopened.\n\n## Why\nAfter a restart the server replays recent `chat.reaction` frames. `ReactionInbox` deduplicates only in memory, so every replayed reaction on one of my messages was treated as new and announced again (e.g. \"X đã thả 👍 vào tin nhắn của bạn: …\" on every launch). The existing `ReactionEvent::historical` gate in the banner and unread loops was never set for these frames.\n\n## How\n- `reactions::mark_session_start()` records the GUI start time (called once in"
    },
    {
      "number": 174,
      "title": "feat(gui): quick heart reaction button and exact @mention highlight",
      "state": "CLOSED",
      "createdAt": "2026-11-17T15:33:07Z",
      "closedAt": "2026-11-27T16:58:06Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- **Quick heart:** hovering a message shows a small round ❤️ button on the bubble's bottom-right corner, as in the official client; one click reacts with a heart.\n- **@mention highlight:** only the tagged name is underlined, not the words after it.\n\n## Why\n- Reacting needed a right-click and a second click.\n- The mention parser guessed the name as up to five words after `@`, so `@Minh Ngọc a xem cuối tuần…` underlined most of the sentence.\n\n## How\n- `quick_react_button` in `gui/messages.rs`: drawn in its own `Area` (Order::Middle) only while the pointer is over the bubble or button and"
    },
    {
      "number": 173,
      "title": "fix(gui): settings popup spacing, borderless message menu, thread list overlap",
      "state": "MERGED",
      "createdAt": "2026-11-17T15:33:03Z",
      "closedAt": "2026-11-22T15:51:11Z",
      "mergedAt": "2026-11-22T15:51:11Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nLayout fixes in three places:\n- **Settings popup:** controls no longer touch or overlap; thinner input borders; visible slider rail.\n- **Message right-click menu:** borderless rows with a hover fill; the translate source list becomes a flyout beside the menu.\n- **Thread list:** long conversation names no longer run under the time.\n\n## Why\n- The Settings sidebar row set `item_spacing.x = 0`, which leaked into every tab: buttons touched, labels overlapped inputs (\"Tên hồ sơ\", proxy field), and the mic slider rail was invisible (same colour as the card).\n- Every context-menu row was a bor"
    },
    {
      "number": 172,
      "title": "fix(gui): keep downloaded videos where sandboxed players can read them",
      "state": "CLOSED",
      "createdAt": "2026-11-17T15:33:01Z",
      "closedAt": "2026-12-03T12:54:52Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nVideos opened in the system player are now saved to `<XDG videos dir>/ctdozlite` (usually `~/Videos/ctdozlite`) on Linux instead of `/tmp`. The leftover \"Windows Media Player\" wording in the video player toasts/tooltip is replaced with neutral text.\n\n## Why\nOn Ubuntu the default VLC is often the snap package. Snap (and flatpak) players have a private `/tmp` and cannot read hidden home folders such as `~/.cache`, so opening a video failed with `cannot open file /tmp/zlite_video_<hash>.mp4 (No such file or directory)`.\n\n## How\n- `data_dir::video_cache_dir()` / `video_cache_path(url)`: Li"
    },
    {
      "number": 171,
      "title": "fix(chat): send reactions with the message's server and client ids",
      "state": "MERGED",
      "createdAt": "2026-11-17T15:32:57Z",
      "closedAt": "2026-11-22T15:48:21Z",
      "mergedAt": "2026-11-22T15:48:21Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nReactions sent from ctdozlite now reach other devices: `send_reaction` puts the message's server id in `rMsg.gMsgID` and its `cliMsgId` in `rMsg.cMsgID`.\n\n## Why\nBefore this change a reaction was accepted by the server (`error_code` 0) and shown locally, but never appeared on the phone or for the other participant. `gMsgID` was filled with `ChatMessage::id`, which prefers `cliMsgId` (see `re-notes/35_exact_message_identity.md`), and `cMsgID` with the message timestamp, so other clients could not match the reaction to a message.\n\n## How\n- New `reaction_target_ids(msg, now)` in `src/chat"
    },
    {
      "number": 169,
      "title": "fix(ui): anti-alias circular avatars and render /-code emoticons",
      "state": "MERGED",
      "createdAt": "2026-11-17T10:36:04Z",
      "closedAt": "2026-11-22T15:50:59Z",
      "mergedAt": "2026-11-22T15:50:59Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Circular avatars (chat list, bubbles, group composites, profile, saved accounts) now have smooth edges instead of a jagged polygon rim.\n- Avatar and thumbnail textures use mipmaps, so large images drawn at ~32 px are no longer grainy.\n- Zalo `/-code` emoticons sent as text (e.g. the quick-like `/-strong`) render as emoji (👍) instead of the raw code.\n\n## Why\n- `paint_circular_image` drew a textured 48-segment mesh. egui anti-aliases its own shapes but not textured meshes, so every avatar edge was aliased; minifying 120–480 px avatars without mipmaps added shimmer/grain.\n- The quick-li"
    },
    {
      "number": 168,
      "title": "fix(storage): use XDG data dir on Linux and migrate legacy data",
      "state": "MERGED",
      "createdAt": "2026-11-17T10:27:19Z",
      "closedAt": "2026-11-22T15:48:15Z",
      "mergedAt": "2026-11-22T15:48:15Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Linux now stores session, history, caches and settings in `$XDG_DATA_HOME/ctdozlite` (default `~/.local/share/ctdozlite`, mode `0700`) instead of the process working directory.\n- First run copies legacy data from the most recently used old folder (working directory or `~`) into the new one; the original is left untouched.\n- macOS is unchanged; Windows keeps the working directory. `--data-dir` and `--profile` behave as before.\n\n## Why\n- On Linux the data folder was the working directory (`data_dir.rs`: \"Non-macOS giữ CWD như cũ\"). Launching from the app menu (cwd = `~`) and from a ter"
    },
    {
      "number": 167,
      "title": "feat(ui): save photos and videos to the OS Downloads folder",
      "state": "MERGED",
      "createdAt": "2026-11-17T10:06:44Z",
      "closedAt": "2026-11-22T15:50:53Z",
      "mergedAt": "2026-11-22T15:50:53Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Download button for photos and videos in chat:\n  - round download button on hover over single photos, album tiles and video thumbnails;\n  - \"Tải ảnh về máy\" in the photo context menu; images/videos sent as files get \"Tải về máy\";\n  - \"Tải về\" button in the image viewer toolbar; the video player's \"Lưu về máy\" uses the same folder.\n- Photos and videos are saved straight into the **OS user's Downloads folder**. Other attachments keep the configurable per-account folder (`download_dir/<UIN>`).\n- The success toast gets a \"Mở thư mục\" button instead of the file manager opening automatical"
    },
    {
      "number": 166,
      "title": "feat(ui): add Linux tray icon with unread dot",
      "state": "MERGED",
      "createdAt": "2026-11-17T09:41:43Z",
      "closedAt": "2026-11-22T15:50:46Z",
      "mergedAt": "2026-11-22T15:50:46Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Linux-only system-tray icon (StatusNotifierItem) that shows a small red dot while there are unread messages.\n- Tooltip and the first menu row show the unread count; clicking the icon raises the window; menu has \"Mở ctdozlite\" and \"Thoát\".\n- New module `src/gui/tray.rs`, wired into `ZaloGuiApp` behind `#[cfg(target_os = \"linux\")]`; new Linux-only dependency `ksni = \"0.3\"`.\n\n## Why\n- On Ubuntu the Dock takes the icon from the `.desktop` file, so the badged window icon (`load_app_icon_with_badge`) is not visible; unread messages go unnoticed while the window is in the background.\n\n## Ho"
    },
    {
      "number": 165,
      "title": "fix(ui): keep Ctrl+V key event when clipboard holds only an image",
      "state": "MERGED",
      "createdAt": "2026-11-17T09:32:48Z",
      "closedAt": "2026-11-22T15:47:25Z",
      "mergedAt": "2026-11-22T15:47:25Z",
      "labels": [],
      "author": {
        "login": "minhngoc2512",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Ctrl+V / Shift+Insert now pastes an image from the clipboard on Linux when the clipboard holds only an image (e.g. Ubuntu screenshots, `image/png` only).\n- One-line patch to the vendored `egui-winit` plus a note in `vendor/egui-winit/PATCHES.md`.\n\n## Why\n- Upstream `egui-winit` turns the paste shortcut into `Event::Paste(text)` and returns early, dropping the key event even when the clipboard has no text.\n- With an image-only clipboard the app therefore saw nothing: `is_clipboard_paste_triggered` never fired and `read_clipboard_image_to_png` (wl-paste / xclip) was never called. Windo"
    },
    {
      "number": 162,
      "title": "fix(chat): report incomplete history sync",
      "state": "MERGED",
      "createdAt": "2026-11-16T14:52:04Z",
      "closedAt": "2026-11-22T15:50:39Z",
      "mergedAt": "2026-11-22T15:50:39Z",
      "labels": [],
      "author": {
        "login": "NamGTitm",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Surface non-fatal polling, preview, and Cloud/group fetch failures in phone sync results.\n- Report stalled history pagination as incomplete instead of silently treating it as complete.\n\n## Why\n- Issue #155 reports history sync that can be incomplete or return no messages.\n- Several phone-sync fetch errors were discarded, and group/Cloud history could stop when the server reported more pages without an advancing cursor.\n- The issue has no `--dev` logs, so the account-specific server-side cause is not confirmed by this change.\n\n## How\n- Keep the existing public `sync_phone_messages_opt"
    },
    {
      "number": 161,
      "title": "fix(ui): stop mention styling at message text",
      "state": "MERGED",
      "createdAt": "2026-11-16T14:10:07Z",
      "closedAt": "2026-11-22T15:48:43Z",
      "mergedAt": "2026-11-22T15:48:43Z",
      "labels": [],
      "author": {
        "login": "NamGTitm",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Stop inline mention styling when lowercase message text follows a capitalized display-name word.\n\n## Why\n- The renderer currently absorbs words such as `dạ anh` into a multi-word `@Hoang Nam` mention, styling ordinary message text as a blue mention.\n\n## How\n- End the mention candidate when a lowercase word follows whitespace, while retaining multi-word names whose parts start with uppercase letters.\n\n## Verification\n- [x] `git diff --check` — passed.\n- [x] `cargo fmt --all -- --check` — ran and failed on existing formatting differences across the repository; no formatter changes were"
    },
    {
      "number": 159,
      "title": "fix(api): implement authentication and CORS for local REST API",
      "state": "CLOSED",
      "createdAt": "2026-11-16T12:16:38Z",
      "closedAt": "2026-12-03T12:54:48Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "NamGTitm",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\n- Require a valid Bearer token for REST and MCP HTTP requests.\n- Restrict CORS to explicitly configured trusted origins and validate loopback Host values.\n\n## Why\n\n- The API previously allowed unauthenticated requests when CTDOZLITE_API_TOKEN was missing and used wildcard CORS.\n\n## How\n\n- Fail closed when the token is missing or invalid; compare tokens in constant time.\n- Allow preflight only for trusted origins; require authentication on the actual request.\n- Add TCP regression tests and Vietnamese configuration and migration instructions.\n\n## Verification\n\n- [x] cargo test --locked "
    },
    {
      "number": 154,
      "title": "fix(chat): stop re-showing reaction banners on every launch",
      "state": "MERGED",
      "createdAt": "2026-11-15T16:03:53Z",
      "closedAt": "2026-11-22T15:50:02Z",
      "mergedAt": "2026-11-22T15:50:02Z",
      "labels": [],
      "author": {
        "login": "ziq3",
        "name": "",
        "is_bot": false
      },
      "body": "## What\r\n- Stop showing OS banners again, on every launch, for reactions that were already shown in an earlier run.\r\n- Persist, per account, how far reaction banners have been handled (`accounts/<uin>/reaction_banner_mark`): a mark (highest server id handled) plus pending ids whose target message was not loaded yet. Show a banner, and count the reaction as unread, only for reactions that are not done yet.\r\n\r\n## Why\r\n- Each connect pulls `610_1`/`611_1` with `lastId: 1`, so the server replays every reaction it still retains.\r\n- The dedup in `ReactionInbox` is in RAM only.\r\n- `ReactionEvent::his"
    },
    {
      "number": 153,
      "title": "fix(net): resolve sync v2 mobile handshake failure and windows sync logger path",
      "state": "CLOSED",
      "createdAt": "2026-11-15T06:06:52Z",
      "closedAt": "2026-11-15T09:00:01Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "nguyenhoclaptrinh",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Align Sync V2 handshake payload with upstream Zalo PC two-phase flow to trigger mobile confirmation prompt.\n- Replace HTTP GET query string with POST form submission on command 12888 to avoid URI line length limits.\n- Resolve Windows sync diagnostic log path under AppData.\n\n## Why\n- Initiating Sync V2 with massive message partition query lists causes HTTP 414 URI Too Long on upstream reverse proxies and causes mobile clients to reject the unconfirmed session.\n- Logging to Unix `/tmp` on Windows silently discards diagnostic logs.\n\n## How\n- Split Sync V2 into an initiation phase (`req."
    },
    {
      "number": 152,
      "title": "fix(ui): suppress console window flicker on windows media thumbnails",
      "state": "CLOSED",
      "createdAt": "2026-11-15T05:59:46Z",
      "closedAt": "2026-11-15T08:59:57Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "nguyenhoclaptrinh",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Suppress console window flicker when loading video thumbnails and native dialogs on Windows.\n\n## Why\n- Subprocesses executed via `std::process::Command::new` without `CREATE_NO_WINDOW` allocate a console host window on Windows, causing visual flicker during chat browsing.\n\n## How\n- Attached `CREATE_NO_WINDOW` (`0x0800_0000`) flag to ffmpeg and powershell subprocess calls on Windows via `std::os::windows::process::CommandExt`.\n- Documented upstream findings in `re-notes/38_sync_v2_handshake_and_windows_fixes.md` and updated ADR 0001.\n\n## Verification\n- [x] `cargo check --lib` passed w"
    },
    {
      "number": 148,
      "title": "feat(ui,media,sync): redesign file cards, fix video playback, polish …",
      "state": "MERGED",
      "createdAt": "2026-11-14T04:54:31Z",
      "closedAt": "2026-11-15T02:33:53Z",
      "mergedAt": "2026-11-15T02:33:53Z",
      "labels": [],
      "author": {
        "login": "Fin12n",
        "name": "",
        "is_bot": false
      },
      "body": "feat(ui,media,sync): redesign file cards, fix video playback, polish composer & sync v2 protobuf\n\n<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran.\n- Tier 3 (protocol/schema/crypto/breaking): add ADR link, evidence and rollback detail.\nUse concise bullets, not paragraphs. Never paste session.json, cookies, zpw_sek/zpw_enk, IMEI or raw captures.\n-->\n\n## What\n- Redesign thẻ tập tin (File Card): bổ sung badge icon 40x40px phân loại màu theo đị"
    },
    {
      "number": 145,
      "title": "fix(sync): load Sync V2 WASM from Zalo PC app.asar",
      "state": "MERGED",
      "createdAt": "2026-11-13T08:37:15Z",
      "closedAt": "2026-11-15T02:33:53Z",
      "mergedAt": "2026-11-15T02:33:53Z",
      "labels": [],
      "author": {
        "login": "gr219",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- \"Đồng bộ tin nhắn từ điện thoại\" now finds the Sync V2 WASM (`libzproto_wasm_bg.*.wasm`) inside an installed Zalo PC's `resources/app.asar`, not only in plain folders.\n- When the phone (V2) step cannot open a session, the sync no longer idles in the 90 s \"waiting for confirmation\" loop; it moves straight on to the pinned / queue / Cloud / group phases.\n- The final summary keeps the reason the phone step failed (\"Không đồng bộ được từ điện thoại: …\") instead of overwriting it.\n- Clearer error when no Zalo PC is installed; the \"Cài Zalo PC…\" hint is no longer printed twice.\n\n## Why\n- O"
    },
    {
      "number": 144,
      "title": "feat(tui): console workspace + LLM providers + agent loop + MCP thread lock + privacy gate",
      "state": "MERGED",
      "createdAt": "2026-11-13T08:28:56Z",
      "closedAt": "2026-11-15T08:59:21Z",
      "mergedAt": "2026-11-15T08:59:21Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nTUI thành mini-workspace per-thread (không đụng bridge):\n- Console `/`: note/watch/stats/script/sum/help/find/privacy/model/provider + popup gợi ý (↑↓/Tab/Enter/Esc), Ctrl+F tìm trong chat (n/N, highlight vàng), sort recency + ghim theo GUI, footer 1 dòng + model indicator, splash boot animation, focus ring + sidebar Ctrl+B, linkify + OSC8 + attachment lines.\n- LLM đa provider (OpenAI-compatible): resolve env → opencode.json → ollama local; registry 20+ hãng (deepseek/minimax/openai/anthropic/google/qwen/moonshot/zhipu/groq/together/fireworks/deepinfra/openrouter/cerebras/novita/silico"
    },
    {
      "number": 143,
      "title": "feat(bridge): Telegram ↔ Zalo text relay + quota LRU + echo-guard",
      "state": "MERGED",
      "createdAt": "2026-11-13T07:45:06Z",
      "closedAt": "2026-11-15T08:59:21Z",
      "mergedAt": "2026-11-15T08:59:21Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nBridge 2 chiều text-only Zalo ⇄ Telegram qua topic map (auto-provision forum topic):\n- `src/tg_bridge.rs` mới: poll Zalo → queue gửi Telegram (`TgJob` + retry backoff);\n  long-poll Telegram → gửi Zalo. Batch flush 1 lần/poll giữ thứ tự.\n- Quota LRU 10GB (`--bridge-quota-gb`), từ chối file đơn quá quota, bảng `bridge_files` + `bridge_sent` (echo-guard riêng, `zalo_privacy` tool).\n- CLI: `--tg-bridge --tg-map --tg-owner [--dry-run] [--media]`. Mặc định text-only; media PR sau.\n- Skip `get_server_info` khi `--offline` (rabbit review).\n\n## Why\nChat với người dùng Zalo từ Telegram; file/ảnh"
    },
    {
      "number": 142,
      "title": "Feature/multi account switcher",
      "state": "MERGED",
      "createdAt": "2026-11-13T06:41:42Z",
      "closedAt": "2026-11-15T02:33:53Z",
      "mergedAt": "2026-11-15T02:33:53Z",
      "labels": [],
      "author": {
        "login": "ducseul",
        "name": "",
        "is_bot": false
      },
      "body": "## What\r\n- Avatar menu lists the signed-in accounts (unread badge per inactive account, check mark on the current one), switches on click, and has a \"Thêm tài khoản\" entry.\r\n- \"Thêm tài khoản\" opens the existing login screen (QR or phone) with a \"Thoát thêm tài khoản\" button that returns to the previous account and cancels any pending QR/password login.\r\n- Inactive accounts keep a passive `zpw_ws` socket: their messages are stored in their own history database and raise OS banners labelled `sender → account`.\r\n- Media is separated per account: image cache in `accounts/<uin>/media_cache`, downl"
    },
    {
      "number": 140,
      "title": "feat(bridge): Telegram ↔ Zalo text relay + quota LRU + echo-guard (PR1)",
      "state": "CLOSED",
      "createdAt": "2026-11-13T04:12:35Z",
      "closedAt": "2026-11-15T09:00:19Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "# feat(bridge): Telegram ↔ Zalo text relay + quota LRU + echo-guard (PR1)\n\n## What\nCầu chat 2 chiều text giữa Zalo thread và Telegram topic:\n- `src/tg_bridge.rs` mới: poll Zalo (tái dùng `poll_new_messages`) → forward sang\n  Telegram (`sendMessage` + `reply_parameters`), Telegram long-poll → gửi về\n  Zalo (`send_message`/`send_group_message`).\n- Topic map `--tg-map \"<tg_chat>[/topic]:<zalo_tid>[,...]\"`, owner gate\n  `--tg-owner`, quota `--bridge-quota-gb` (mặc định 10), `--dry-run`.\n- SQLite: bảng `bridge_files` (msg↔path↔tg_file_id↔zalo_url↔offset) +\n  `bridge_sent(tg_key)` echo-guard riêng ("
    },
    {
      "number": 137,
      "title": "feat(tui): console workspace + LLM providers + MCP thread lock + privacy gate",
      "state": "MERGED",
      "createdAt": "2026-11-12T10:36:00Z",
      "closedAt": "2026-11-15T08:59:21Z",
      "mergedAt": "2026-11-15T08:59:21Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nTUI thành mini-workspace per-thread: console lệnh `/` (note/watch/stats/script/sum/help/find/privacy/model/provider) với popup gợi ý, Ctrl+F tìm trong chat (n/N, highlight), sort recency + ghim theo GUI, footer hiện model đang dùng, splash boot animation.\n\nLLM đa provider (OpenAI-compatible): resolve env → opencode.json → ollama local; registry hãng (deepseek/minimax/openai/anthropic/google/qwen/moonshot/zhipu/groq/together/xAI/Mistral/Nga+TQ...); `fetch_models` live từ server; key qua Keychain (`zlite --auth`), không đọc auth file app khác.\n\nAgent loop `--agent --thread`: decide→act→l"
    },
    {
      "number": 136,
      "title": "fix(gui): gate poll-driven relayout + cache sidebar filter/sort",
      "state": "MERGED",
      "createdAt": "2026-11-12T10:25:50Z",
      "closedAt": "2026-11-15T02:33:53Z",
      "mergedAt": "2026-11-15T02:33:53Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Worker poll 1.2s gửi `ThreadsUpdated` vô điều kiện → relayout toàn bộ message list mỗi tick kể cả khi không có tin mới.\n- Sidebar filter+sort ~1300 threads chạy lại mỗi frame repaint.\n- Thêm fingerprint gate (id/preview/len/last-msg/unread) và sidebar cache 500ms.\n\n## Why\nFixes #135 — bản 0.1.1 ăn 100% CPU trên máy yếu (Air 2020 i3). Đo trên Mac: idle 43% → 20%, RAM 864MB → 421MB.\n\n## How\n- `src/gui/worker.rs`: fingerprint trước khi send, bỏ tick không đổi.\n- `src/gui/workspace.rs` + `src/gui.rs`: cache filtered+sorted indices (`ThreadListCache`, `MsgHits`).\n\n## Verification\n- [x] `c"
    },
    {
      "number": 134,
      "title": "fix(chat): preserve url in rich link forward text fallback",
      "state": "MERGED",
      "createdAt": "2026-11-12T01:38:10Z",
      "closedAt": "2026-11-15T02:33:53Z",
      "mergedAt": "2026-11-15T02:33:53Z",
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "- In send_link_message_with_client_id: when sendlink fails, text fallback retains URL even if caption omitted it\n- In forward_message_with_client_id: add rich-link card forwarding flow and robust text fallback\n- In parse_chat_message: prioritize link cards over photo CDN thumbnails and correctly classify MessageKind::Link\n- Add comprehensive regression tests in tests/test_message_forward.rs\n\n<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran."
    },
    {
      "number": 132,
      "title": "Fix UI ux",
      "state": "CLOSED",
      "createdAt": "2026-11-11T07:40:28Z",
      "closedAt": "2026-11-11T18:29:18Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Fin12n",
        "name": "",
        "is_bot": false
      },
      "body": "<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran.\n- Tier 3 (protocol/schema/crypto/breaking): add ADR link, evidence and rollback detail.\nUse concise bullets, not paragraphs. Never paste session.json, cookies, zpw_sek/zpw_enk, IMEI or raw captures.\n-->\n\n## What\n-\n\n## Why\n-\n\n## How\n-\n\n## Verification\n- [x] `cargo test --locked`\n- [x] `cargo clippy --all-targets -- -D warnings`\n- [x] `cargo fmt --all --check`\n- [x] Manual: <GUI/TUI, OS, flow,"
    },
    {
      "number": 129,
      "title": "feat(media): replace FFmpeg call video with native capture and bundled H.264",
      "state": "CLOSED",
      "createdAt": "2026-11-10T07:22:49Z",
      "closedAt": "2026-11-15T09:01:04Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\n- Replace FFmpeg call-video discovery, capture, preview and decoding with native camera APIs and bundled source-built OpenH264.\n- Rebase onto current upstream v0.1.0, preserving native Wasmtime Sync v2, persisted read points and upstream UI behavior.\n- Retain the reviewed account/history isolation, camera-off, reaction replay and read-receipt fixes.\n\n## Why\n\n- Call video should work without an FFmpeg executable/library or runtime codec download.\n- Integrate the feature without reverting the newer sync, read-point and UI changes already on main.\n\n## How\n\n- Pin Nokhwa 0.10.11 and source"
    },
    {
      "number": 127,
      "title": "feat(ui): attach many files and send photos as one album",
      "state": "MERGED",
      "createdAt": "2026-11-09T03:35:53Z",
      "closedAt": "2026-11-15T08:59:21Z",
      "mergedAt": "2026-11-15T08:59:21Z",
      "labels": [],
      "author": {
        "login": "gr219",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Composer attachment queue (up to 50 files, same limit as Zalo PC): paste, drag-and-drop, screenshots and pickers now **append** instead of replacing the previous file.\n- `Ctrl+V` pastes every copied file — Explorer `CF_HDROP` (all entries, any type), Finder (NSURL via JXA), Linux `text/uri-list` — not only the first image.\n- Attach button opens **Chọn File / Chọn Thư mục**; file and image dialogs are multi-select; folder pick queues the visible top-level files (skips hidden, empty, subfolders).\n- Queue strip above the composer: thumbnails or file-type tiles, click a tile to drop it, "
    },
    {
      "number": 125,
      "title": "fix(chat): show contact aliases in the friend list",
      "state": "CLOSED",
      "createdAt": "2026-11-09T02:21:25Z",
      "closedAt": "2026-11-11T18:29:11Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "gr219",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- The friend list (\"Danh sách bạn bè\") and the sidebar now show the alias (tên gợi nhớ) the user set for a contact on the phone or official Zalo app, the same name \"Nhật Ký\" already shows.\n- `SidebarPresentation::contact_name` marks names from the friend list (`getfriends` `displayName`). These names win in `merge_thread_into` and are no longer overridden by `hydrate_threads`.\n- `upsert_thread` now stores the latest real name. Placeholders (`''`, `Người dùng …`, `Nhóm …`, all-digit IDs) never overwrite a stored name.\n- `displayName` is preferred over `zaloName` in `resolve_thread_names"
    },
    {
      "number": 124,
      "title": "fix(unread): persist thread read-point to prevent recount on app reopen (#119)",
      "state": "MERGED",
      "createdAt": "2026-11-08T12:41:34Z",
      "closedAt": "2026-11-08T12:46:41Z",
      "mergedAt": "2026-11-08T12:46:41Z",
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Fixes #119.\n\n- Add last_read_msg_id column to threads table with migration and ON CONFLICT preservation\n- Persist read-point to active account SQLite on thread selection\n- Restore last_seen_id during thread hydration\n- Don't clear unread counts on session refresh under the same account\n- Only count incoming messages newer than last_seen_id for newly loaded threads\n- Add unit test verifying read-point roundtrip and re-upsert preservation\n\n<!-- This is an auto-generated comment: release notes by coderabbit.ai -->\n\n<!-- coderabbit-ai-generated:v1 -->\n\n## Summary by CodeRabbit\n\n* **New Features**\n"
    },
    {
      "number": 121,
      "title": "feat: OS banner, reaction unread, preview file, vanish, voice, UI Zalo + fix 13 issues",
      "state": "MERGED",
      "createdAt": "2026-11-08T04:42:48Z",
      "closedAt": "2026-11-11T18:28:24Z",
      "mergedAt": "2026-11-11T18:28:24Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "# PR body — feat/reaction-noti-preview → ctdoteam1110:main\n\n## feat: OS banner, reaction unread, preview file, vanish, voice, UI Zalo + fix 13 issues (trên v0.0.9)\n\n15 commit, đối chiếu hành vi Zalo PC chính thức 26.11.10. Giữ nguyên incoming_popup + chime + reaction_inbox của upstream.\n\n### Đợt 1 — notification & preview\n1. **Preview file đa dạng** (`c11b030`): video thumbnail inline (CDN/ffmpeg); voice bubble ▶ + duration, mở player ngoài; doc-card phân loại PDF/Word/Excel/PPT + Mở/Lưu. Không dep mới.\n2. **OS banner ngoài app** (`2b72e46`, `74f183c`): module `os_notify` dùng chung; tin mới ("
    },
    {
      "number": 113,
      "title": "Codex/macos arm64 public release",
      "state": "CLOSED",
      "createdAt": "2026-11-06T17:40:40Z",
      "closedAt": "2026-11-15T09:01:00Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "lebad280324",
        "name": "",
        "is_bot": false
      },
      "body": "<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran.\n- Tier 3 (protocol/schema/crypto/breaking): add ADR link, evidence and rollback detail.\nUse concise bullets, not paragraphs. Never paste session.json, cookies, zpw_sek/zpw_enk, IMEI or raw captures.\n-->\n\n## What\n-\n\n## Why\n-\n\n## How\n-\n\n## Verification\n- [ ] `cargo test --locked`\n- [ ] `cargo clippy --all-targets -- -D warnings`\n- [ ] `cargo fmt --all --check`\n- [ ] Manual: <GUI/TUI, OS, flow,"
    },
    {
      "number": 105,
      "title": "feat(ui): add native download folder picker, direct UI customizer, message quote-reply, and forward dialog",
      "state": "CLOSED",
      "createdAt": "2026-11-05T08:18:55Z",
      "closedAt": "2026-11-11T18:29:15Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "cuongdm75",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- **R1 (Download Directory)**: Replaces file picker with native Windows COM folder dialog (`IFileOpenDialog` with `FOS_PICKFOLDERS`, `SHBrowseForFolderW` / PowerShell fallbacks). Auto-creates missing target directories and displays full directory tooltips.\n- **R2 (UI Customization)**: Adds direct visual theme customizer in Appearance settings:\n  - Font family selector (`Be Vietnam Pro`, `Segoe UI`, `Arial`, `Tahoma`) with full Vietnamese glyph fallbacks.\n  - UI scaling slider (80%..=140%) with quick preset buttons (90%, 100%, 110%, 125%).\n  - Native color pickers (`color_edit_button_sr"
    },
    {
      "number": 104,
      "title": "Feat/liquid glass",
      "state": "CLOSED",
      "createdAt": "2026-11-05T06:29:01Z",
      "closedAt": "2026-11-15T09:00:57Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "lebad280324",
        "name": "",
        "is_bot": false
      },
      "body": "<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran.\n- Tier 3 (protocol/schema/crypto/breaking): add ADR link, evidence and rollback detail.\nUse concise bullets, not paragraphs. Never paste session.json, cookies, zpw_sek/zpw_enk, IMEI or raw captures.\n-->\n\n## What\n-\n\n## Why\n-\n\n## How\n-\n\n## Verification\n- [ ] `cargo test --locked`\n- [ ] `cargo clippy --all-targets -- -D warnings`\n- [ ] `cargo fmt --all --check`\n- [ ] Manual: <GUI/TUI, OS, flow,"
    },
    {
      "number": 99,
      "title": "fix(harness): retry notification helper spawn on ETXTBSY",
      "state": "MERGED",
      "createdAt": "2026-11-05T00:39:34Z",
      "closedAt": "2026-11-06T16:19:09Z",
      "mergedAt": "2026-11-06T16:19:09Z",
      "labels": [],
      "author": {
        "login": "gr219",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- `native_notifications::invoke` now spawns the helper through a new `spawn_helper`. It retries up to 5 times (10, 20, … 50 ms backoff) when spawning fails with `ErrorKind::ExecutableFileBusy` (`ETXTBSY`).\n- Every other spawn error still maps to `HelperUnavailable`.\n\n## Why\n- The `Cargo Test Suite (Linux x86_64)` job failed on `main` at `477d6de` (a README-only commit) in [run 41862925699](https://github.com/ctdoteam1110/ctdozlite/actions/runs/41862925699):\n  - `mock_executable_timeout_and_missing_helper` returned `Err(HelperUnavailable)` where `Err(Timeout)` was expected.\n  - The same"
    },
    {
      "number": 97,
      "title": "feat(chat): lock composer for restricted group members",
      "state": "MERGED",
      "createdAt": "2026-11-04T14:27:49Z",
      "closedAt": "2026-11-06T16:48:50Z",
      "mergedAt": "2026-11-06T16:48:50Z",
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Respect group posting restrictions and administrator roles.\n- Show a localized notice when members cannot send messages.\n\n## Why\n- Match Zalo’s group chat behavior when only the owner and deputies can post.\n\n## How\n- Read `lockSendMsg` and group administrator metadata during group refresh.\n- Hide the composer for restricted members; show a Vietnamese or English notice based on the selected language.\n\n## Verification\n- [x] Library tests: 190 passed, 1 ignored.\n- [ ] `cargo test --locked` — full suite not completed.\n- [ ] `cargo clippy --all-targets -- -D warnings`\n- [ ] `cargo fmt --a"
    },
    {
      "number": 96,
      "title": "feat(chat): import Zalo Desktop backups",
      "state": "CLOSED",
      "createdAt": "2026-11-04T13:29:01Z",
      "closedAt": "2026-11-15T09:00:55Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "Leoaxo098",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\n- Add local Zalo Desktop V2 backup import: decrypt and validate archives, merge messages, and restore matched media in conversations.\n- Recover account keys locally; preserve existing history and make repeat imports safe.\n\n## Why\n\n- Let users recover backed-up Zalo history and attachments in ctdozlite without exposing account keys or private backup data.\n\n## How\n\n- Stream and validate encrypted archives before a transactional SQLite merge.\n- Match conversations and messages by identity while retaining richer existing records.\n- Recover keys locally and connect matched media to convers"
    },
    {
      "number": 93,
      "title": "fix(gui): restore Linux IME composition events",
      "state": "MERGED",
      "createdAt": "2026-11-04T08:19:47Z",
      "closedAt": "2026-11-11T18:28:24Z",
      "mergedAt": "2026-11-11T18:28:24Z",
      "labels": [],
      "author": {
        "login": "TraiNguyenVan",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung\n- Chuyển tiếp sự kiện preedit và commit của bộ gõ tiếng Việt trên Linux qua bản vá tích hợp `egui-winit`.\n- Xem sự kiện IME `Enabled` là thông báo tiêu điểm nhập liệu, không phải trạng thái đang ghép chữ.\n\n## Lý do\n- Trước đây, nội dung từ bộ gõ Linux không được chuyển đúng vào các ô nhập liệu; thao tác Enter cũng có thể bị chặn khi IME chỉ vừa được bật.\n\n## Cách thực hiện\n- Đưa `egui-winit 0.29.1` vào repository và chỉnh sửa để chuyển tiếp các sự kiện ghép chữ trên Linux.\n- Cập nhật trạng thái IME phía ứng dụng để chỉ bắt đầu ghép chữ khi nhận được preedit.\n\n### Trước khi sửa\n\nhtt"
    },
    {
      "number": 92,
      "title": "fix/upstream-clipboard-dibfix(ui): validate Windows clipboard DIB layouts",
      "state": "CLOSED",
      "createdAt": "2026-11-04T06:36:40Z",
      "closedAt": "2026-11-06T17:02:51Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "bqqhuy",
        "name": "",
        "is_bot": false
      },
      "body": "## What\nHarden the Windows `CF_DIB` / `CF_DIBV5` clipboard fallback with a small pure-Rust decoder and eight synthetic regression tests.\n\n## Why\nThe current reader advertises DIBV5 support but only probes/requests format 8 (`CF_DIB`), so a clipboard exposing only format 17 is missed. It also treats bitfield pixels as fixed BGRA, which swaps colors for alternative masks and mishandles 10-bit channels/alpha. Dimensions, planes and compression are not fully validated before allocating the destination bitmap.\n\n## How\n- Add a checked layout parser: at most 80 MiB input, 8192 per edge and 16 million"
    },
    {
      "number": 90,
      "title": "fix(ui): paste clipboard images into composer on macOS",
      "state": "CLOSED",
      "createdAt": "2026-11-04T05:02:38Z",
      "closedAt": "2026-11-15T09:00:23Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "zt-hky",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- `Cmd+V` dán ảnh từ Clipboard vào khung chat trên macOS (ảnh chụp màn hình, \"Copy Image\" từ trình duyệt/Preview, file ảnh copy trong Finder) → hiện thanh xem trước có sẵn, nhập chú thích, `Enter` để gửi.\n- Menu chuột phải khung chat hiển thị `Cmd+V` trên macOS.\n\n## Why\n- `egui-winit` 0.29.1 (`on_keyboard_input`) chỉ phát `Event::Paste` khi Clipboard có **text**, rồi `return` — sự kiện nhấn `V` bị nuốt, chỉ còn sự kiện nhả. Với Clipboard chỉ chứa ảnh, `is_clipboard_paste_triggered` không bao giờ kích hoạt ngoài Windows (Windows đã có workaround `GetAsyncKeyState`).\n- `read_clipboard_im"
    },
    {
      "number": 85,
      "title": "fix(chat): wait for file_done before sending async file attachments",
      "state": "MERGED",
      "createdAt": "2026-11-04T03:14:32Z",
      "closedAt": "2026-11-04T15:31:38Z",
      "mergedAt": "2026-11-04T15:31:38Z",
      "labels": [],
      "author": {
        "login": "gr219",
        "name": "",
        "is_bot": false
      },
      "body": "## What\r\n- `send_attachment` now waits for the `act_type: \"file_done\"` control event to get the `fileUrl` before calling `asyncfile/msg` (file, document and video sends).\r\n- New `fileId`-keyed waiter registry in `src/chat.rs`. It is fed by the GUI WebSocket loop (`src/gui/worker.rs`) and the `lp_control` poller (`src/call.rs`). An event that arrives before its waiter registers is kept for 120s.\r\n- Chunk upload failures and non-zero `error_code` from `asyncfile/upload` are now returned as errors. Previously the loop hit `break` silently.\r\n\r\n## Why\r\n- Resolves #75: picking a file with the 📎 butt"
    },
    {
      "number": 78,
      "title": "feat(chat): nhóm chat, chống thu hồi, forward media, gửi ảnh gốc HD, chụp màn hình & typing/seen",
      "state": "MERGED",
      "createdAt": "2026-11-03T07:24:58Z",
      "closedAt": "2026-11-06T16:03:00Z",
      "mergedAt": "2026-11-06T16:02:59Z",
      "labels": [],
      "author": {
        "login": "hoanglong149",
        "name": "",
        "is_bot": false
      },
      "body": "## Mô tả các tính năng & sửa lỗi (Resolves #76, Resolves #77, Resolves #79)\n\nPR này bao gồm toàn bộ các tính năng hoàn thiện trải nghiệm trò chuyện, quản lý nhóm và các tương tác cốt lõi trên `ctdozlite`:\n\n### 1. Hiển thị Avatar thật & Tên người gửi trong nhóm chat (Closes #76)\n• Bổ sung `WorkerCmd::FetchGroupMembers`: gọi `fetch_group_profiles` (`getmg-v2`) và `get_mini_profiles` (`/api/social/group/members`) để lấy thông tin thành viên (`displayName`, `avatar` URL, vai trò `creator`/`admin`).\n• Xây dựng map avatar & tên người gửi trong nhóm chat để bubble tin nhắn hiển thị avatar tròn thật v"
    },
    {
      "number": 70,
      "title": "Claude/v0.1.2",
      "state": "CLOSED",
      "createdAt": "2026-11-02T13:30:57Z",
      "closedAt": "2026-11-15T09:00:52Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "quangthoai1985",
        "name": "",
        "is_bot": false
      },
      "body": "<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran.\n- Tier 3 (protocol/schema/crypto/breaking): add ADR link, evidence and rollback detail.\nUse concise bullets, not paragraphs. Never paste session.json, cookies, zpw_sek/zpw_enk, IMEI or raw captures.\n-->\n\n## What\n-\n\n## Why\n-\n\n## How\n-\n\n## Verification\n- [ ] `cargo test --locked`\n- [ ] `cargo clippy --all-targets -- -D warnings`\n- [ ] `cargo fmt --all --check`\n- [ ] Manual: <GUI/TUI, OS, flow,"
    },
    {
      "number": 69,
      "title": "Claude/a8 media",
      "state": "CLOSED",
      "createdAt": "2026-11-02T13:30:43Z",
      "closedAt": "2026-11-15T09:00:27Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "quangthoai1985",
        "name": "",
        "is_bot": false
      },
      "body": "<!--\nTier guide (see docs/standards/git-flow-and-pr-matrix.md):\n- Tier 1 (docs/typo/deps): keep What + Why, delete the rest.\n- Tier 2 (feature/bugfix/refactor): fill every section, tick the checks you ran.\n- Tier 3 (protocol/schema/crypto/breaking): add ADR link, evidence and rollback detail.\nUse concise bullets, not paragraphs. Never paste session.json, cookies, zpw_sek/zpw_enk, IMEI or raw captures.\n-->\n\n## What\n-\n\n## Why\n-\n\n## How\n-\n\n## Verification\n- [ ] `cargo test --locked`\n- [ ] `cargo clippy --all-targets -- -D warnings`\n- [ ] `cargo fmt --all --check`\n- [ ] Manual: <GUI/TUI, OS, flow,"
    },
    {
      "number": 65,
      "title": "feat(ui): add Linux close-to-tray setting",
      "state": "CLOSED",
      "createdAt": "2026-11-02T05:52:00Z",
      "closedAt": "2026-11-15T09:00:49Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "esvm4",
        "name": "",
        "is_bot": false
      },
      "body": "- Add a persisted Linux-only close-to-tray preference.\\n- Add a StatusNotifier tray item for restore and quit actions.\\n- Preserve Ctrl+Q as an explicit application exit.\n\nCo-Authored-By: Claude Opus 5 <noreply@anthropic.com>\n"
    },
    {
      "number": 62,
      "title": "feat(chat): khôi phục bộ tính năng chat trên upstream v0.0.4",
      "state": "CLOSED",
      "createdAt": "2026-11-02T00:38:31Z",
      "closedAt": "2026-11-15T09:00:45Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung và mục tiêu\n\nPR này khôi phục các phần tính năng còn lại từ nhánh phát triển cũ lên upstream v0.0.4, lấy `20e742c` làm nền. Mục tiêu là giữ lại tính năng đã xây dựng nhưng nối chúng vào kiến trúc worker, mô hình tin nhắn và vòng đời hiện tại của upstream, thay vì chép đè nguyên GUI archive.\n\nThay đổi có cả phần người dùng nhìn thấy như **emoji, reaction, mention, ảnh và điều hướng lịch sử**, lẫn nền tảng cần thiết để các phần đó giữ đúng dữ liệu khi tải lại, đổi tài khoản, gửi lỗi hoặc hủy đồng bộ.\n\n## Thay đổi cụ thể và lý do\n\n### 1. Emoji inline, Unicode và nội dung sao chép\n\n**T"
    },
    {
      "number": 61,
      "title": "fix(chat): hợp nhất tin nhắn theo định danh chính xác",
      "state": "MERGED",
      "createdAt": "2026-11-01T22:29:16Z",
      "closedAt": "2026-11-02T04:32:29Z",
      "mergedAt": "2026-11-02T04:32:29Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Thay đổi\n- Hợp nhất tin nhắn bằng định danh chính xác trong thread, preview và lịch sử nhóm; giữ các tin khác nhau dù trùng nội dung và thời gian.\n- Giữ client ID xuyên suốt thao tác gửi và phản hồi worker, tránh nhân đôi khi server push đến trước acknowledgement.\n- Giữ thời gian server khi acknowledgement cục bộ đến muộn, không đảo thứ tự cuộc trò chuyện.\n\n## Lý do\n- So khớp theo nội dung hoặc thời gian có thể làm mất tin hợp lệ; chỉ thêm tin cục bộ sau phản hồi cũng có thể tạo bản sao.\n- Đây là phần nền được tách để tiếp tục đóng góp các tính năng đã xây mà không kéo theo toàn bộ nhánh tù"
    },
    {
      "number": 60,
      "title": "feat(ui): điều hướng tới tin nhắn trích dẫn đã nạp",
      "state": "MERGED",
      "createdAt": "2026-11-01T22:28:26Z",
      "closedAt": "2026-11-02T04:32:36Z",
      "mergedAt": "2026-11-02T04:32:36Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Thay đổi\n- Nhấn phần trích dẫn để cuộn tới và làm nổi bật tin nhắn gốc đã nạp trong cuộc trò chuyện.\n- Định vị theo định danh chính xác, không đoán theo nội dung hay thời gian. Báo rõ khi chưa nạp hoặc định danh không duy nhất.\n\n## Lý do\n- Upstream đã hiển thị trích dẫn nhưng chưa có thao tác quay về tin gốc. Đây là phần được tách từ nhánh tính năng đã xây, không gửi lại nền dữ liệu đã được nhận.\n\n## Cách thực hiện\n- Phân giải tham chiếu server/client theo namespace và từ chối kết quả mơ hồ.\n- Mở rộng cửa sổ dựng tin nhắn khi cần, cuộn tới hàng đích và làm nổi bật trong ba giây.\n- Gắn trạng"
    },
    {
      "number": 59,
      "title": "feat(ui): hiển thị trạng thái quyền thông báo macOS",
      "state": "MERGED",
      "createdAt": "2026-11-01T22:16:31Z",
      "closedAt": "2026-11-02T04:32:41Z",
      "mergedAt": "2026-11-02T04:32:41Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Thay đổi\n- Thêm phần hiển thị trạng thái quyền thông báo macOS và nút yêu cầu quyền riêng trong Cài đặt.\n- Chỉ bổ sung phần quản lý quyền của cầu nối thông báo native đã có trong bản tùy biến. Chưa gửi thông báo native, để không bỏ qua kiểm tra tài khoản, tắt tiếng và trạng thái cửa sổ.\n\n## Lý do\n- Helper `DailyNotifier.app` đã được đóng gói, nhưng công tắc thông báo của ứng dụng chưa thể hiện quyền do hệ điều hành cấp.\n- Không tự xin quyền khi khởi động hoặc đăng nhập; bật công tắc thông báo không đồng nghĩa với yêu cầu cấp quyền macOS.\n\n## Cách thực hiện\n- Worker gọi helper bất đồng bộ, g"
    },
    {
      "number": 55,
      "title": "feat(chat): bảo toàn định danh và trạng thái tin nhắn",
      "state": "MERGED",
      "createdAt": "2026-11-01T14:14:31Z",
      "closedAt": "2026-11-01T15:18:16Z",
      "mergedAt": "2026-11-01T15:18:15Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung\n- Tách model tin nhắn và trạng thái thành PR độc lập: loại tin, wire identity, delivery state, unread policy, reaction summary/replay ledger và sidebar presentation.\n- Bổ sung các pure helper `message_model`, `reactions`, `unread`, export cho library/binary và giá trị mặc định tại các constructor hiện có.\n\n## Lý do\n- Giữ định danh và metadata gốc qua các lần merge; tránh đánh đồng unread với kích thước history batch hoặc xóa reaction khi nhận snapshot cũ.\n- Cung cấp nền nhỏ nhất cho các PR adapter tiếp theo mà không phụ thuộc PR format hoặc mang toàn bộ UI/network thay đổi vào cùng"
    },
    {
      "number": 54,
      "title": "feat(core): tải cập nhật có giới hạn và hoàn tác",
      "state": "MERGED",
      "createdAt": "2026-11-01T14:05:14Z",
      "closedAt": "2026-11-01T15:27:08Z",
      "mergedAt": "2026-11-01T15:27:08Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung\n- Thêm module độc lập để tải release có giới hạn dung lượng/deadline, kiểm tên asset, size, SHA-256 tùy chọn và chữ ký định dạng executable.\n- Cài đặt giao dịch qua sibling staging/backup, launcher callback và hoàn tác nếu launch thất bại; hỗ trợ portable deferred stage/abort/drop.\n\n## Lý do\n- Ngăn ghi gói chưa xác thực lên bản đang chạy và giữ được bản cũ khi thay thế hoặc khởi chạy thất bại.\n\n## Cách thực hiện\n- Nền độc lập mới nhất: upstream `main` tại `1345f5d0cfd24fdb7d54e5caf3a88e3e3b2acd4a`, đã bao gồm các PR upstream #40 và #41. Giữ nguyên thay đổi build/performance và các "
    },
    {
      "number": 53,
      "title": "feat(media): giới hạn tài nguyên và cô lập cache",
      "state": "MERGED",
      "createdAt": "2026-11-01T14:05:09Z",
      "closedAt": "2026-11-01T15:23:04Z",
      "mergedAt": "2026-11-01T15:23:04Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung\n- Thêm module độc lập cho tải media có giới hạn, định danh cache theo tài khoản/thread/message/chất lượng và lỗi có kiểu.\n- Có cancellation ticket, ghi original qua file tạm riêng, cache account-isolated, prune cache, LRU texture và admission giới hạn trước khi spawn.\n\n## Lý do\n- Cung cấp lớp tài nguyên dùng lại để hạn chế bộ nhớ, dung lượng đĩa và số job đồng thời; không trộn adapter GUI vào PR nền tảng.\n\n## Cách thực hiện\n- Nền độc lập mới nhất: upstream `main` tại `1345f5d0cfd24fdb7d54e5caf3a88e3e3b2acd4a`, đã bao gồm các PR upstream #40 và #41. Giữ nguyên thay đổi build/perform"
    },
    {
      "number": 52,
      "title": "fix(session): ghi phiên bằng thay thế nguyên tử",
      "state": "MERGED",
      "createdAt": "2026-11-01T14:05:04Z",
      "closedAt": "2026-11-01T15:18:19Z",
      "mergedAt": "2026-11-01T15:18:19Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung\n- Ghi `session.json` qua file tạm riêng có quyền `0600` trên Unix, flush hoàn chỉnh rồi rename thay thế.\n- Bổ sung kiểm thử ghi lần hai, lỗi thay thế không phá đích, dọn file tạm và roundtrip định dạng phiên.\n\n## Lý do\n- Tránh cắt cụt file phiên khi ghi thất bại; giữ định dạng `SavedSession` và luồng đăng nhập hiện có.\n\n## Cách thực hiện\n- Nền độc lập mới nhất: upstream `main` tại `1345f5d0cfd24fdb7d54e5caf3a88e3e3b2acd4a`, đã bao gồm các PR upstream #40 và #41. Giữ nguyên thay đổi build/performance và các phần không liên quan của upstream.\n- Không thêm dependency, không đổi `Cargo"
    },
    {
      "number": 51,
      "title": "feat(ci): đóng gói và kiểm tra helper macOS độc lập",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:09:23Z",
      "closedAt": "2026-11-01T15:18:05Z",
      "mergedAt": "2026-11-01T15:18:05Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Nội dung\n- Đóng gói độc lập 5 helper macOS theo đúng arm64, x86_64 hoặc universal của app.\n- Rebase nguyên patch lên upstream `1345f5d`; 23 file, +1349/-0, không sửa Rust hoặc giao thức.\n\n## Lý do\n- Gói macOS cần đầy đủ helper với kiến trúc đồng nhất và contract headless có thể tái lập.\n\n## Cách thực hiện\n- Compile từng Swift slice, liên kết tĩnh zstd 1.5.7 đã kiểm SHA256 và đưa BSD license vào bundle.\n- Public build không tải/đóng gói codec JS/WASM bên ngoài; missing-assets trả lỗi có hướng dẫn local opt-in.\n- Giữ tên binary mới `ctdozlite` trong workflow, validator và fixture; các CI jobs"
    },
    {
      "number": 50,
      "title": "chore(ci): strip symbols from release binaries",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:31Z",
      "closedAt": "2026-11-01T13:29:43Z",
      "mergedAt": "2026-11-01T13:29:43Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- `[profile.release] strip = true`: Windows release exe 33.4 MB → 24.9 MB\n\n## Why\n- The release exe carried its symbol table\n\n## How\n- strip only; codegen unchanged. Thin LTO + `codegen-units = 1` reached 15.3 MB but used more CPU during the first seconds after start in my measurements, so it is left out\n\n## Verification\n- [x] `cargo test --locked` (107 passed)\n- [ ] `cargo clippy --all-targets -- -D warnings`: `main` already fails it (56 lib warnings); this branch adds none (per-lint counts compared with `main`)\n- [ ] `cargo fmt --all --check`: `main` is not fmt-clean; the touched hun"
    },
    {
      "number": 49,
      "title": "fix(ci): link the Windows icon on the GNU toolchain",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:28Z",
      "closedAt": "2026-11-01T13:29:47Z",
      "mergedAt": "2026-11-01T13:29:47Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- `cargo build` works on `x86_64-pc-windows-gnu` (MSYS2 / MinGW) again\n\n## Why\n- `build.rs` passes the raw `app_icon.res` to the linker; GNU ld cannot read `.res`, so the GNU build fails at link time\n\n## How\n- On `target_env = \"gnu\"`, `windres` (MinGW binutils) converts the `.res` to a COFF object which is linked instead; MSVC path unchanged\n\n## Verification\n- [x] `cargo test --locked` (107 passed)\n- [ ] `cargo clippy --all-targets -- -D warnings`: `main` already fails it (56 lib warnings); this branch adds none (per-lint counts compared with `main`)\n- [ ] `cargo fmt --all --check`: `m"
    },
    {
      "number": 48,
      "title": "perf(ui): load the CJK fallback font only when CJK text appears",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:25Z",
      "closedAt": "2026-11-01T13:29:55Z",
      "mergedAt": "2026-11-01T13:29:55Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Startup RAM 253 MB → 196 MB when no Han / Kana / Hangul text is present (offline fixture: fake session, 303 threads, 200 messages per 1-1 thread, 62k rows in `zalo_history.db`, network blocked); unchanged once CJK text shows up\n\n## Why\n- `setup_custom_fonts` read `msyh.ttc` (~20 MB) or another CJK font at every start and egui kept it for the whole run\n\n## How\n- Fonts are built without it; `ensure_cjk_font` rebuilds them with the same CJK fallback the first time such text appears in the loaded threads, a `ThreadsUpdated` batch or the composer\n- Same font list and fallback order as bef"
    },
    {
      "number": 47,
      "title": "perf(ui): render only what is on screen",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:21Z",
      "closedAt": "2026-11-01T13:30:00Z",
      "mergedAt": "2026-11-01T13:30:00Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Idle RAM 208 MB → 162–166 MB, idle CPU 3.0–3.4 % → 0.6–1.2 % (offline fixture: fake session, 303 threads, 200 messages per 1-1 thread, 62k rows in `zalo_history.db`, network blocked, a 2 000-message group open)\n\n## Why\n- egui laid out every bubble of the open chat each frame (2 000 galleys per repaint in a large group) and painted every thread row, downloading every avatar\n- Each group bubble scanned all threads to find the sender avatar\n- Images were decoded twice (validate, then use) on the 2-thread async runtime and kept as full-size textures (~8 MB per 1080p photo, never freed) a"
    },
    {
      "number": 46,
      "title": "perf(ui): move the message poll timer into the worker",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:19Z",
      "closedAt": "2026-11-01T19:06:35Z",
      "mergedAt": "2026-11-01T19:06:35Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- The GUI no longer repaints every 1.2 s while idle; idle CPU 3.0–3.4 % → 2.3–2.7 % of one core (offline fixture: fake session, 303 threads, 200 messages per 1-1 thread, 62k rows in `zalo_history.db`, network blocked; the fixture itself triggers a reconnect event every ~2.4 s, so a real idle session saves more)\n\n## Why\n- The `PollMessages` trigger lived in `update()`, so `request_repaint_after(1200 ms)` re-laid out the whole UI forever just to fire a timer\n\n## How\n- A tokio interval in the worker sends `PollMessages` (the handler already skips while a long-poll is in flight or logged o"
    },
    {
      "number": 45,
      "title": "feat(chat): resumable history sync for groups and Cloud",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:15Z",
      "closedAt": "2026-11-01T19:06:35Z",
      "mergedAt": "2026-11-01T19:06:35Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "> Draft. Stacked on #43 (first commit). Not yet exercised against a live account (my phone camera cannot scan the login QR right now); it reuses the same `getoldv2` call and digit-only cursor rule as the existing `LoadGroupHistory` backfill. Overlaps in purpose with the history parts of #42; happy to close if that lands first.\n\n## What\n- Settings → \"Đồng bộ ngay\" pages old history for every group and \"Cloud của tôi\" into `zalo_history.db`, with progress in the status line and a \"Dừng\" button\n- Each run resumes from the oldest stored server message, so pressing it again goes further back\n- \"Tải"
    },
    {
      "number": 44,
      "title": "perf(store): open the window faster with a large history",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:13Z",
      "closedAt": "2026-11-01T13:29:51Z",
      "mergedAt": "2026-11-01T13:29:51Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "> Stacked on #43 (first commit). Please review the last 3 commits; I will rebase once #43 lands.\n\n## What\n- Window shows in 0.61–0.70 s instead of 1.04–1.12 s with a large history (Windows 11, release build, offline fixture: fake session, 303 threads, 200 messages per 1-1 thread, 62k rows in `zalo_history.db`, network blocked)\n\n## Why\n- Every hydrate ran `DELETE FROM messages WHERE text = 'sendBubbleMessage'` (full table scan) and loaded every `(msg_id, thread_id)` row in the database into a HashMap\n- `new()` hydrated from SQLite a second time and rewrote `threads_cache.json` right after `main"
    },
    {
      "number": 43,
      "title": "fix(store): return the newest rows from messages_for",
      "state": "MERGED",
      "createdAt": "2026-11-01T13:04:04Z",
      "closedAt": "2026-11-01T13:29:53Z",
      "mergedAt": "2026-11-01T13:29:53Z",
      "labels": [],
      "author": {
        "login": "GrootTheDeveloper",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- `messages_for(thread, n)` returns the newest `n` messages (still oldest-first) instead of the oldest `n`\n- `persist_threads` runs in one transaction\n\n## Why\n- `ORDER BY ts ASC LIMIT n` handed back the *oldest* rows, so any thread with more stored history than the hydrate limit (200 at startup, 500 when opened) reopened on stale messages and the newest ones were missing\n- In autocommit every inserted row was its own fsync\n\n## How\n- `SELECT ... FROM (SELECT ... ORDER BY ts DESC LIMIT ?2) ORDER BY ts ASC`\n- `BEGIN` / `COMMIT` around the existing loop, `ROLLBACK` on error\n\n## Verificatio"
    },
    {
      "number": 42,
      "title": "docs(chat): mục lục các PR nhỏ thay thế bản tổng",
      "state": "CLOSED",
      "createdAt": "2026-11-01T12:30:11Z",
      "closedAt": "2026-11-01T13:37:47Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "# PR #42: chuỗi đóng góp đã rebase và chia theo dependency\n\nKhông yêu cầu review/merge monolith này. Giữ nguyên source cũ để tham chiếu; mỗi PR bên dưới có delta riêng.\n\n## Nền và trạng thái hiện tại\n\n- Upstream `main`: `1345f5d0cfd24fdb7d54e5caf3a88e3e3b2acd4a`; đã có #40/#41 và các thay đổi history/render/CJK, GNU/MSVC icon, release strip, đổi binary thành `ctdozlite`, avatar nhóm và group-call/audio mới.\n- Integration tip: `20a7412a5a78c722a709f12252ce5fe30f6a3db7`. Đã giải quyết conflict bằng cách giữ identity/account scope/paging/emoji/media của chuỗi cùng thay đổi upstream, không chọn đè"
    },
    {
      "number": 41,
      "title": "fix(store): chọn thư mục dữ liệu ghi được trước khi khởi động",
      "state": "MERGED",
      "createdAt": "2026-11-01T12:06:21Z",
      "closedAt": "2026-11-01T13:15:57Z",
      "mergedAt": "2026-11-01T13:15:56Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Thay đổi (What)\n\nBổ sung cơ chế chọn và kiểm tra thư mục dữ liệu **trước khi mở phiên đăng nhập, cache, log hoặc cơ sở dữ liệu**:\n\n- `--data-dir <PATH>` và `--data-dir=PATH` để chọn rõ thư mục dữ liệu.\n- `--print-data-dir` để chuẩn bị, in thư mục được chọn rồi thoát trước các thao tác khác.\n- `--version`/`-V` thoát trước khi chuẩn bị nơi lưu dữ liệu, không tạo Application Support chỉ để xem phiên bản.\n\n**Phạm vi PR: fix độc lập về khởi động/lưu trữ. UI tổng thể chưa được tối ưu/hoàn thiện, không phải lý do loại các tính năng có UI khỏi đóng góp. Chỉ mới kiểm thử trên Mac (macOS 27.0.1, Appl"
    },
    {
      "number": 40,
      "title": "fix(chat): hiển thị giờ tin nhắn theo múi giờ hệ điều hành",
      "state": "MERGED",
      "createdAt": "2026-11-01T12:06:16Z",
      "closedAt": "2026-11-01T12:56:10Z",
      "mergedAt": "2026-11-01T12:56:10Z",
      "labels": [],
      "author": {
        "login": "thuongtin",
        "name": "",
        "is_bot": false
      },
      "body": "## Thay đổi (What)\n\nSửa cách hiển thị thời gian tin nhắn và hội thoại để dùng **múi giờ của hệ điều hành**, thay vì mặc định hiển thị UTC từ phép chia epoch.\n\n**Phạm vi PR: fix độc lập về tính đúng đắn của thời gian. UI tổng thể chưa được tối ưu/hoàn thiện, không phải lý do loại các tính năng có UI khỏi đóng góp. Chỉ mới kiểm thử trên Mac (macOS 27.0.1, Apple Silicon arm64); Windows và Linux chưa được kiểm thử.**\n\n## Lý do (Why)\n\nCách tính giờ cũ lấy epoch, chia giây rồi modulo 24. Kết quả là giờ UTC chứ không phải giờ địa phương của người dùng. Ví dụ với timestamp `1793467800000` và `TZ=Asia/"
    },
    {
      "number": 39,
      "title": "ci(pr): thêm bot kiểm tra PR tự động miễn phí 100%",
      "state": "CLOSED",
      "createdAt": "2026-11-01T11:19:38Z",
      "closedAt": "2026-11-01T11:21:05Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Thêm job `pr-guard` vào workflow CI.\n- Tự động quét và chặn commit nhầm `session.json`, database `*.db`, file log hoặc credentials.\n- Kiểm tra chuẩn tiêu đề Conventional Commits.\n- Kiểm tra độ dài mô tả PR.\n- Xuất bảng Checklist đánh giá tự động trực tiếp trên tab Summary của PR.\n\n## Why\n- Miễn phí 100%, bảo vệ repo an toàn mà không cần thêm API key nào.\n\n## Verification\n- Chạy thử nghiệm trên chính PR này."
    },
    {
      "number": 37,
      "title": "ci(pr): thêm bot kiểm tra PR tự động miễn phí 100%",
      "state": "CLOSED",
      "createdAt": "2026-11-01T11:08:00Z",
      "closedAt": "2026-11-01T11:16:37Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "cypherdo37",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Thêm workflow `.github/workflows/pr-check.yml` kiểm tra tự động cho mọi Pull Request.\n- Kiểm tra bảo mật: chặn commit nhầm `session.json`, `*.db`, file log hoặc credentials.\n- Kiểm tra chuẩn tiêu đề Conventional Commits và mô tả PR.\n- Kiểm tra format mã nguồn Rust (`cargo fmt`).\n- Tự động comment bảng checklist đánh giá lên PR bằng `github-actions[bot]` mà không cần bất kỳ API key nào.\n\n## Why\n- Team nhỏ, cần tự động hóa việc review cơ bản và chặn rò rỉ dữ liệu nhạy cảm mà hoàn toàn miễn phí.\n\n## Verification\n- Workflow tự kích hoạt và chạy trên chính PR này."
    },
    {
      "number": 36,
      "title": "docs: test gemini code assist bot",
      "state": "CLOSED",
      "createdAt": "2026-11-01T11:02:25Z",
      "closedAt": "2026-11-01T11:04:21Z",
      "mergedAt": null,
      "labels": [],
      "author": {
        "login": "TIPC1110",
        "name": "",
        "is_bot": false
      },
      "body": "Test PR to verify @gemini-code-assist bot review"
    },
    {
      "number": 30,
      "title": "fix(session): keep session.json on network errors, prompt only on a real expiry",
      "state": "MERGED",
      "createdAt": "2026-11-01T09:53:59Z",
      "closedAt": "2026-11-01T10:45:58Z",
      "mergedAt": "2026-11-01T10:45:58Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "> Independent of #29, but both touch `session.rs`: #29 rewrites the domain heal path, this one the session status path. Merging #29 first keeps the conflict trivial.\n\n## What\n\n- `SessionStatus { Valid, Expired, Unreachable }` replaces `validate_session() -> bool`. Only `error_code` `600` / `-102` mean the credentials are gone; transport, HTTP, parse and unrelated codes are `Unreachable`.\n- `SessionError` carries the numeric code, so `send()` and the seven `chat.rs` call sites no longer bury it in a formatted string, and `is_session_expired_error(&str)` (substring matching) is gone.\n- `session."
    },
    {
      "number": 29,
      "title": "fix(net): let verified endpoints win over zpw_service_map_v3",
      "state": "MERGED",
      "createdAt": "2026-11-01T07:51:20Z",
      "closedAt": "2026-11-01T10:45:09Z",
      "mergedAt": "2026-11-01T10:45:09Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n\n- `Domains::heal_from_verified()` restores every endpoint listed in `endpoints::SERVICE_MAP_V3` whenever a session is loaded, so a verified constant always wins over what `session.json` kept.\n- `Domains::apply_service_map()`: `zpw_service_map_v3` now only fills keys that have no verified entry (`group_cloud_message`), or slots that are still empty.\n- `Domains::default()` heals itself, so a fresh QR login no longer starts on the `p*-msg-chat.zaloapp.com` / `p*-ctl-chat.zaloapp.com` long-polling hosts.\n- `load_from_file()` heals every verified host (was 3 of 13) after rescuing legacy `l"
    },
    {
      "number": 28,
      "title": "Add macOS x86_64 build to CI workflow",
      "state": "MERGED",
      "createdAt": "2026-11-01T07:47:58Z",
      "closedAt": "2026-11-01T10:45:58Z",
      "mergedAt": "2026-11-01T10:45:58Z",
      "labels": [],
      "author": {
        "login": "vuhuymicrosoft-bot",
        "name": "",
        "is_bot": false
      },
      "body": ""
    },
    {
      "number": 26,
      "title": "ci(macos): build native Intel (x86_64) .dmg alongside Apple Silicon",
      "state": "MERGED",
      "createdAt": "2026-11-01T07:43:51Z",
      "closedAt": "2026-11-01T10:45:58Z",
      "mergedAt": "2026-11-01T10:45:58Z",
      "labels": [],
      "author": {
        "login": "quangnguyenn98",
        "name": "",
        "is_bot": false
      },
      "body": "Turn the macos-dmg job into an arm64/x86_64 matrix (macos-14 and macos-15-intel), suffix the .dmg and artifact names with the arch, and update the release notes and README accordingly."
    },
    {
      "number": 25,
      "title": "docs: user-facing feature matrix + mdBook docs site (build only, deploy pending)",
      "state": "MERGED",
      "createdAt": "2026-11-01T07:23:30Z",
      "closedAt": "2026-11-01T10:45:58Z",
      "mergedAt": "2026-11-01T10:45:58Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Add `docs/TINH_NANG.md`: a 38-row feature matrix over login, messaging, history, friends, calls and platform.\n- Add `docs/DA_BIET.md`: a page generated from the live GitHub issue list, never hand-edited.\n- Extend `docs/KHAC_PHUC_SU_CO.md` with session expiry, friend-list 404, multi-account working directories and re-scan QR cases.\n- Add `book.toml`, `scripts/gen-known-issues.sh`, `scripts/build-docs.sh` and `.github/workflows/docs.yml` to render `docs/*.md` as a static site.\n- Link the matrix from `README.md`, `docs/README.md` and `docs/SUMMARY.md`.\n\n## Why\n- Issue #3 asks for a feat"
    },
    {
      "number": 18,
      "title": "fix(release): derive version from Cargo.toml and generate release notes",
      "state": "MERGED",
      "createdAt": "2026-11-01T06:30:43Z",
      "closedAt": "2026-11-01T10:45:58Z",
      "mergedAt": "2026-11-01T10:45:58Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## What\n- Make `Cargo.toml` the single source of truth for the release version.\n- Derive every artifact name, package metadata and installer version from it in CI.\n- Replace the hand-written release body with GitHub's generated notes (merged PRs).\n\n## Why\n- Issue #2: `v0.0.2` shipped 9 assets still named `0.0.1` because the version was hardcoded in 6 places.\n- Release descriptions were maintained by hand and duplicated the README install section.\n- A tag could be pushed with a version that did not match the source.\n\n## How\n- Add a `prepare` job that resolves the version once through `cargo met"
    },
    {
      "number": 11,
      "title": "docs(harness): add engineering standards and issue workflow",
      "state": "MERGED",
      "createdAt": "2026-11-01T05:43:08Z",
      "closedAt": "2026-11-01T10:45:05Z",
      "mergedAt": "2026-11-01T10:45:05Z",
      "labels": [],
      "author": {
        "login": "ngxccc",
        "name": "",
        "is_bot": false
      },
      "body": "## What\r\n- Add `AGENTS.md` with build/test commands, architecture map and non-negotiables.\r\n- Add `GLOSSARY.md` with session/protocol/chat/runtime vocabulary and `INV-1..4`.\r\n- Add nine standards under `docs/standards/`: comments, API/errors, SQLite, concurrency, testing, security, git flow, issue tracking, domain docs.\r\n- Add `docs/adr/README.md` template + index; link the standards from `docs/README.md`.\r\n- Add GitHub issue forms (bug, feature, task, sub-issue) and ignore local agent tooling artifacts.\r\n\r\n## Why\r\n- There was no single source of truth for comment style, error handling, SQLite"
    }
  ]
};
