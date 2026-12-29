# ctdozlite

**[Tiếng Việt](README.md)** · **[English](docs/i18n/README_EN.md)** · **[한국어](docs/i18n/README_KO.md)** · **[日本語](docs/i18n/README_JA.md)** · **[简体中文](docs/i18n/README_ZH.md)**

[![Website](https://img.shields.io/badge/website-ctdozlite.ctdo.net-0068FF.svg)](https://ctdozlite.ctdo.net/)
[![Release](https://img.shields.io/github/v/release/ctdoteam1110/ctdozlite?label=release)](https://github.com/ctdoteam1110/ctdozlite/releases)
[![CI & Release](https://github.com/ctdoteam1110/ctdozlite/actions/workflows/ci-release.yml/badge.svg)](https://github.com/ctdoteam1110/ctdozlite/actions/workflows/ci-release.yml)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-blue.svg)](https://github.com/ctdoteam1110/ctdozlite/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

Client Zalo Desktop thuần **Rust** (`eframe`/`egui` + `ratatui`), kết nối trực tiếp API & WebSocket của Zalo Web/PC — **không Electron, không Chromium, không Node.js**.

- **Tải nhanh:** [Website](https://ctdozlite.ctdo.net/) · [GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases) · [Hướng dẫn cài đặt](docs/CAI_DAT.md)
- **Tra cứu trước khi mở Issue:** [Tính năng & giới hạn](docs/TINH_NANG.md) · [Lỗi đã biết](docs/DA_BIET.md) · [Xử lý sự cố](docs/KHAC_PHUC_SU_CO.md)

![Cảnh báo miễn trừ trách nhiệm & sở hữu trí tuệ](docs/assets/warning-vi.svg)

> [!CAUTION]
> **Miễn trừ trách nhiệm:** Dự án chỉ phục vụ học tập & nghiên cứu tương thích giao thức (*Educational & Interoperability Research Only*), **hoàn toàn phi thương mại** (không thu phí, không quảng cáo, không thu thập dữ liệu) và **không liên kết với VNG / Zalo**. Chi tiết pháp lý & cam kết gỡ bỏ trong 72h xem tại mục [Pháp lý & Ghi công](#-pháp-lý--ghi-công).

![Giao diện ctdozlite v0.1.9 Native trên Windows 11](ctdozlite_landing/assets/app-real.png)

| Cài đặt (Dark Mode) | Cài đặt (Light Mode) | Gợi ý `:emoji` (`#318`) |
| :---: | :---: | :---: |
| ![Cài đặt Dark Mode](ctdozlite_landing/assets/shot-settings-dark.webp) | ![Cài đặt Light Mode](ctdozlite_landing/assets/shot-settings-light.webp) | ![Gợi ý emoji shortcode](ctdozlite_landing/assets/shot-emoji.webp) |
| **Nhãn dán & Emoji nổi** | **In ảnh trực tiếp (`#277`)** | **Gọi Video ZRTP thuần Rust** |
| ![Popover Nhãn dán và Emoji](ctdozlite_landing/assets/shot-stickers.webp) | ![Cửa sổ in ảnh trực tiếp](ctdozlite_landing/assets/shot-print.webp) | ![Cửa sổ gọi video ZRTP](ctdozlite_landing/assets/shot-call.webp) |

---

## Có gì mới trong v0.2.1

- **Chính thức ([`v0.2.1`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.1) — `eframe`/`egui 0.38.1`):**
  - **Upload ảnh/tệp song song 4 chunk & giải mã JXL thuần Rust (`#432`, `#436`, `#438`, `#439`, `7a4f0f8`):** Tải lên đa luồng kèm tính MD5 chạy nền, hỗ trợ CDN redirect mới (`dlfl.vn → flchat.vn`), decode `.jxl` không cần `ffmpeg`, tự đổi cache đĩa sang PNG và nâng GPU `texture_lru` lên **64 MB**.
  - **Trải nghiệm nhắn tin & bảo mật hoàn thiện (`#384`, `#421`, `#433`, `#434`, `#435`, `#440`, `#441`):** Giữ ảnh/voice chờ gửi đúng hội thoại khi đổi chat, tự focus ô nhắn tin khi mở chat, reply quote bấm toàn khung + fallback SQLite, modal xác nhận bỏ ghim, menu chuột phải tự lật lên trên, mốc đã đọc monotonic chống trùng thông báo và modal khóa bảo mật sắc nét (chấm PIN vector + footer ghim đáy).
  - **Hẹn giờ/Nhắc hẹn, Dán Excel, Tùy chọn Cài đặt, Tiếng Anh & Linux X11 (`#386`–`#407`, `#419`, `#420`, `#422`, `#431`):** Chế độ dán bảng tính Excel (`image`/`text`/`ask`), nối đầy đủ hình nền avatar / tin nhắn nhanh `/` / tìm GIF, mở rộng bản dịch tiếng Anh, sửa 33 mã emoticon Zalo, phân biệt giải tán/bị xóa/tự rời nhóm và hết kẹt clipboard ảnh >1 MB trên Linux X11. Xem chi tiết tại [Changelog v0.2.1](CHANGELOG.md#021---2026-12-29).
- **Chính thức trước đó ([`v0.2.0`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.2.0) — `eframe`/`egui 0.38.1`):**
  - **Chủ đề (Theme Engine) & Nền tảng Plugin/Extension thuần Rust (`plugin/theme` + `plugin/extension`):** Hỗ trợ chủ đề Giáng sinh, Tết, Trung thu kèm hiệu ứng nền 0% CPU khi ẩn; kiến trúc Extension kiểu Chrome/Obsidian (Kho cộng đồng cookieless, JSON-RPC sidecar host, native `egui` UI Kit, 3 gói khởi đầu `quick-replies-vi`, `cyberpunk-neon`, `halloween-night`).
  - **Định dạng văn bản RTF (`Ctrl+Shift+X`) & ~85 mã cảm xúc Zalo cổ điển:** In đậm/nghiêng/gạch chân/màu chữ theo vùng chọn ngay trong khung nhập + đầy đủ `:B`, `:D`, `:)`, `/-beer`…
  - **Windows 11 WinRT Toast (`#288`) & Huy hiệu chưa đọc trên Taskbar/Dock (`#354`):** Thông báo góc gốc Windows 11 kèm logo app, avatar tròn, trả lời nhanh và badge số tin chưa đọc trên Taskbar Windows / Dock macOS.
  - **Popup Thông tin tài khoản (`#315`), Thanh Khôi phục 5s & Trải nghiệm File:** Xem hồ sơ từ avatar sidebar, khôi phục tin nhắn trong 5 giây khi xóa/thu hồi, xem file nội bộ tới 64 MB kèm *Save As* native.
  - **Tìm kiếm FTS5 không dấu, Webcam Native, `egui 0.38.1` & Vá lỗi (`#350`, `#353`, `#355`):** RAM khi chờ chỉ **~10,6 – 12,9 MB**, giữ IME Tiếng Việt ổn định, hết ô trống sau khi xóa, hết lặp thẻ cuộc gọi nhỡ, chống auto-seen khi ẩn cửa sổ và đạt 0 cảnh báo bảo mật CodeQL. Nhánh cũ `egui 0.29` được bảo tồn tại [`legacy/egui-0.29`](https://github.com/ctdoteam1110/ctdozlite/tree/legacy/egui-0.29). Xem đầy đủ tại [Changelog v0.2.0](CHANGELOG.md#020---2026-12-23).
- *Các bản phát hành trước ([`v0.1.9`](CHANGELOG.md#019---2026-12-21) · [`v0.1.8`](CHANGELOG.md#018---2026-12-15) · [`v0.1.7`](CHANGELOG.md#017---2026-12-12) · [`v0.1.6`](CHANGELOG.md#016---2026-12-08)):* Tin nhắn thoại native (`#285`), copy ảnh clipboard (`#306`), lưới album mosaic (`#280`), Win32 DWM Windows 11, Linux Wayland/D-Bus, Pure-Rust Phone Sync V2 (`#274`), mã hóa `session_vault` và SQLite WAL đa tài khoản.

## ⚡ Hiệu năng thực tế (`v0.1.4` → `v0.2.0`)

| Chỉ số (Windows 11) | Zalo PC (Electron) | `ctdozlite` (Rust Native) |
| :--- | :--- | :--- |
| **RAM khi chờ (Private WS / Task Manager)** | 1.800 – 1.975 MB | **~10,6 – 12,9 MB** *(v0.2.0 `egui 0.38.1`; tự trim về ~31 MB sau thao tác, đỉnh ~96,7 MB khi lướt ảnh/chat — tiết kiệm >95%)* |
| **RAM Total Working Set** | 1.800 – 1.975 MB | **~25,7 – 30 MB** khi chờ · **~70,7 MB** trung bình 30s *(v0.1.8: ~97 MB)* |
| **Số tiến trình nền** | 7 tiến trình | **1 tiến trình duy nhất** |
| **Kích thước binary** | ~136 MB | **~47,6 MB** *(~17,2 MB khi strip symbols)* |
| **Khởi động cửa sổ** | 2,5 – 4,0 giây | **~0,04 – 0,15 giây** |
| **Phụ thuộc runtime** | Chromium + Node.js | **Thuần native** (`ffmpeg` tùy chọn khi gọi video) |

---

## ✨ Tính năng nổi bật

- **Nhắn tin & Media thời gian thực:** Chat 1-1, Nhóm, Cloud của tôi, trả lời trích dẫn, chuyển tiếp, thả cảm xúc (`❤️` hover nhanh), ghim, thu hồi, bình chọn nhóm (Polls), `@mention` chuẩn UTF-16, dán ảnh `Ctrl+V` / `Cmd+V`, gợi ý sticker tiếng Việt và xem trực tiếp PDF/SVG/Word/Excel/PPT/CSV/tệp nén/mã nguồn.
- **Đồng bộ lịch sử Dual Sync thuần Rust:** Tự động thử iOS Sync V2 thuần Rust ([#274](https://github.com/ctdoteam1110/ctdozlite/pull/274), không cần Wasmtime mặc định) và chuyển sang Android Sync V1 (RSA-2048 + AES-256 + LZMA2) nếu cần.
- **Quản lý dữ liệu 3 tầng & Đa tài khoản:** Lưu trữ SQLite WAL tách biệt theo từng tài khoản (`accounts/<uin>_history.db`), phân tách dung lượng **Media / Bộ nhớ đệm / Hệ thống**, dọn dẹp nhanh và đổi thư mục lưu trữ.
- **Khóa PIN 4 số & Khay hệ thống:** Đặt PIN khóa nhanh (`Ctrl+L`), tự khóa khi máy rảnh/ngủ, ẩn nội dung thông báo; hỗ trợ System Tray trên Windows & Linux.
- **Gọi thoại & Video 1-1 thuần Rust:** Báo hiệu cuộc gọi, bắt tay ZRTP, âm thanh `cpal` + `opus` và video H.264 RTP/RTCP không cần `ZaloCall.exe`.
- **GUI + TUI + Tự động hóa:** Giao diện desktop `egui` (Dark/Light) hoặc terminal `ratatui`, tích hợp Local REST/MCP Server, kịch bản Rhai, hẹn giờ gửi tin và cầu nối 2 chiều Telegram ↔ Zalo.

---

## 📥 Cài đặt & Sử dụng nhanh

Tải gói dựng sẵn mới nhất tại **[GitHub Releases](https://github.com/ctdoteam1110/ctdozlite/releases)** (xem kiểm tra SHA-256 chi tiết ở [`docs/CAI_DAT.md`](docs/CAI_DAT.md)):

| Hệ điều hành | Gói phát hành | Cách dùng |
| :--- | :--- | :--- |
| **Windows** | Bộ cài `.exe` / Portable `.exe` | Chạy bộ cài hoặc mở trực tiếp `ctdozlite.exe` |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | Mở `.dmg`, kéo `ctdozlite.app` vào `/Applications` |
| **Linux** | `.deb` (chuẩn & glibc 2.31), `.rpm`, `.AppImage`, `.tar.gz` | Cài qua `apt`/`dnf` hoặc `chmod +x` rồi chạy `.AppImage` |

### Lệnh CLI thường dùng

| Lệnh | Chức năng |
| :--- | :--- |
| `ctdozlite --gui` | Mở giao diện đồ họa desktop *(mặc định)* |
| `ctdozlite --tui --qr` | Mở giao diện Terminal (TUI) kèm mã QR đăng nhập |
| `ctdozlite --data-dir <PATH> --gui` | Chỉ định thư mục riêng lưu session, DB, media & cache |
| `ctdozlite --gui --dev` | Bật thêm khay chẩn đoán mạng (Dev Inspector) |
| `ctdozlite --logout` | Đăng xuất và xóa phiên lưu cục bộ |

<details>
<summary><b>🛠️ Tự biên dịch từ mã nguồn (Windows / Linux / macOS) — Nhấn để mở</b></summary>

Yêu cầu: **Rust stable**, **CMake 3.15+**, trình biên dịch C/C++ (để biên dịch tĩnh `libopus` & `sqlite3`), và `ffmpeg` trong `PATH` *(tùy chọn cho gọi video)*. Với CMake 4.x, đặt `CMAKE_POLICY_VERSION_MINIMUM=3.5`.

```bash
# Linux (Ubuntu/Debian cài phụ thuộc trước):
# sudo apt install -y build-essential cmake pkg-config libasound2-dev libxcb-render0-dev \
#   libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libgtk-3-dev zenity xclip wl-clipboard ffmpeg

git clone https://github.com/ctdoteam1110/ctdozlite.git
cd ctdozlite
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin ctdozlite
```

Trên Windows PowerShell: `$env:CMAKE_POLICY_VERSION_MINIMUM="3.5"; cargo build --release --locked --bin ctdozlite` → đầu ra `target\release\ctdozlite.exe`.
</details>

---

## 🔒 Bảo mật & Quyền riêng tư

![Cảnh báo bảo mật dữ liệu & khóa phiên](docs/assets/security-vi.svg)

> [!CAUTION]
> - **Bảo vệ khóa phiên (`SESSION_SECURITY.md`):** Tệp `session.json` (từ `v0.1.7` được mã hoá cục bộ qua `session_vault` — DPAPI trên Windows, khóa theo máy/người dùng trên macOS/Linux) chứa thông tin phiên `zpw_sek`, `zpw_enk` và IMEI. Tuyệt đối **không gửi, đính kèm vào Issue hay commit** `session.json`, `*.db`, `app_settings.json`, `*.log`. Nếu lỡ lộ, mở ngay Zalo trên điện thoại (*Cài đặt → Tài khoản và bảo mật → Lịch sử đăng nhập*) để đăng xuất.
> - **Dữ liệu hoàn toàn cục bộ:** Mặc định ứng dụng chỉ kết nối trực tiếp máy chủ Zalo chính thức (giống `chat.zalo.me`). Nội dung chat chỉ đi tới bên thứ ba khi chính bạn bật **Trợ lý AI** (endpoint LLM tự chọn) hoặc **Cầu nối Telegram ↔ Zalo**.

---

## 📚 Tài liệu dự án

| Tài liệu | Nội dung |
| :--- | :--- |
| [Tính năng & giới hạn](docs/TINH_NANG.md) | Trạng thái hoạt động thực tế của từng tính năng |
| [Hướng dẫn cài đặt](docs/CAI_DAT.md) · [Sử dụng](docs/HUONG_DAN_SU_DUNG.md) | Cài đặt đa nền tảng, kiểm tra SHA-256, phím tắt & cờ CLI |
| [Kiến trúc hệ thống](docs/KIEN_TRUC_HE_THONG.md) · [Giao thức](docs/GIAO_THUC_ZALO.md) | Thiết kế UI/Worker, SQLite WAL, `ParamCipher v2` & `signkey` |
| [Xử lý sự cố](docs/KHAC_PHUC_SU_CO.md) · [Cầu nối Telegram](docs/CAU_TELEGRAM_ZALO.md) | Bảng mã lỗi Zalo thường gặp & thiết lập đồng bộ Telegram |
| [AGENTS.md](AGENTS.md) · [SESSION_SECURITY.md](SESSION_SECURITY.md) | Quy chuẩn bảo mật, đóng góp mã nguồn & cổng kiểm tra tự động |

---

## 🏆 Đóng góp (Contributors)

### 💻 Người đóng góp PR & Mã nguồn

Cảm ơn **35 thành viên** đã đóng góp **147 Pull Requests đã merge** xây dựng `ctdozlite`:

<a href="https://ctdozlite.ctdo.net/contributors.html#prs">
  <img src="docs/assets/pr-contributors.png" width="860" alt="Danh sách avatar người đóng góp PR & mã nguồn cho ctdozlite">
</a>

### 🐛 Đóng góp Issue & Báo lỗi

Cảm ơn **94 thành viên** đã báo lỗi và đề xuất **205 Issues** giúp `ctdozlite` ngày càng ổn định:

<a href="https://ctdozlite.ctdo.net/contributors.html#issues">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/issue-leaderboard-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/issue-leaderboard-light.png">
    <img src="docs/assets/issue-leaderboard-light.png" width="860" alt="Bảng xếp hạng đóng góp Issue & báo lỗi cho ctdozlite">
  </picture>
</a>

👉 Xem danh sách đầy đủ, tìm kiếm và theo dõi đóng góp tại **[Bảng vàng Contributors](https://ctdozlite.ctdo.net/contributors.html)**.

<details>
<summary><b>Chi tiết đóng góp tiêu biểu (Key Contributors)</b></summary>

| Thành viên | GitHub | Đóng góp chính |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | Kiến trúc lõi, VoIP engine, `egui` shell, Danh bạ/Nhật ký, App Lock, Quản lý dữ liệu 3 tầng & phát hành |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | GUI modular, Atom One Dark, MCP/REST API, Hẹn giờ tin nhắn, Auto-Updater & xử lý 25+ Issues |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10 PRs: `--data-dir`, macOS helpers, atomic session, media cache, updater, định danh tin nhắn & trích dẫn |
| **Đỗ Mạnh Cường** | [@cuongdm75](https://github.com/cuongdm75) | Chọn thư mục tải native, tùy chỉnh UI, trả lời trích dẫn, chuyển tiếp tin nhắn & bảo toàn link card |
| **Trần Đức Thịnh** | [@Fin12n](https://github.com/Fin12n) | Thiết kế lại thẻ tập tin, phát video trực tiếp, cải tiến UI/UX & giải mã Sync V2 protobuf |
| **hoanglong149** | [@hoanglong149](https://github.com/hoanglong149) | Wasmtime Sync V2, chống thu hồi, tối ưu CPU/RAM, TUI + LLM Agent & cầu nối Telegram ↔ Zalo |
| **ngxccc · TraiNguyenVan · ducseul · gr219 · GrootTheDeveloper · minhngoc2512 · Leoaxo098 · ziq3 · NamGTitm · Keinamvy · NguyenThoaizippro · thanhtrieunguyen · teexiii · Trinity030-dev · bangpham9706 · khonloi** | Cộng đồng GitHub | Pure-Rust Sync V2 ([`#274`](https://github.com/ctdoteam1110/ctdozlite/pull/274)), macOS `Cmd+V`/`NSImage` ([`#273`](https://github.com/ctdoteam1110/ctdozlite/pull/273)), đồng bộ tắt thông báo & `download_dir` ([`#269`](https://github.com/ctdoteam1110/ctdozlite/pull/269), [`#275`](https://github.com/ctdoteam1110/ctdozlite/pull/275)), zoom xem ảnh 25%/notch ([`#282`](https://github.com/ctdoteam1110/ctdozlite/pull/282)), bộ gõ Linux IME, đa tài khoản, album đa tệp, Tray, Twemoji & Polls |

</details>

---

## 🙏 Pháp lý & Ghi công

`ctdozlite` trân trọng cảm ơn **VNG Corporation** và đội ngũ **Zalo** đã xây dựng nền tảng nhắn tin phục vụ hàng chục triệu người dùng Việt Nam.

- **Không sở hữu thương hiệu & Không phân phối lại mã gốc:** Toàn bộ ứng dụng được viết lại độc lập bằng Rust từ nghiên cứu phân tích tĩnh gói cài đặt công khai nhằm mục đích học tập tương thích giao thức. Chúng tôi không sở hữu thương hiệu/logo `Zalo` (chỉ dùng ở mức mô tả tương thích) và không đóng gói mã máy hay tài nguyên gốc của Zalo trong bản phát hành.
- **Tài nguyên thử nghiệm bên thứ ba:** Bộ ảnh thử nghiệm `src/assets/ami_fat_cat/` (tác phẩm của họa sĩ gốc) không thuộc quyền sở hữu của dự án và sẽ được **gỡ bỏ ngay lập tức** khi chủ sở hữu yêu cầu. Thư mục `web-bundle/` trước đây đã được gỡ bỏ hoàn toàn khỏi kho mã nguồn.
- **Cam kết phản hồi trong 72 giờ:** Mọi yêu cầu hợp pháp từ VNG Corporation, đại diện Zalo hoặc chủ sở hữu quyền (gỡ bỏ, đổi tên, điều chỉnh nội dung) qua **GitHub Issues** hoặc email maintainer đều được phản hồi và thực thi trong vòng **72 giờ**.

## 📜 Giấy phép

Phân phối dưới giấy phép kép **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** cho mục đích học tập và nghiên cứu kỹ thuật hệ thống.
