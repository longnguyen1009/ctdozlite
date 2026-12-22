# CitiLap Desk (ctdozlite Rust/egui Omnichannel Fork)

Fork của `ctdozlite` (giữ remote `upstream` trỏ về `https://github.com/ctdoteam1110/ctdozlite.git`) được mở rộng thêm chế độ **CitiLap Đa Kênh** kết nối tới **CitiLap Bridge (`/api/desk/v1/*`)**.

## Kiến trúc chống xung đột Upstream
- Toàn bộ mã mở rộng nằm gọn trong 2 file độc lập:
  - `src/citilap_bridge.rs`: HTTP + SSE client kết nối `/api/desk/v1/*` và push sự kiện Zalo về Bridge.
  - `src/gui/citilap_desk.rs`: Giao diện `egui` 3 cột (Kênh/Hội thoại · Khung chat + AI Draft · CRM Tag/Ghi chú + Kho CitiLap Truth Guardrail + Gửi Spec-Card).
- Lõi Zalo gốc (`sync_proto.rs`, `zproto_host.rs`, `call.rs`, `store.rs`) được giữ nguyên hoàn toàn để dễ dàng cập nhật bằng `git fetch upstream && git rebase upstream/main`.

## Biên dịch trên Windows
1. Cài Rust toolchain (nếu chưa có):
   ```powershell
   winget install --id Rustlang.Rustup -e
   ```
2. Build bản release:
   ```powershell
   .\desk\build_desk.ps1
   ```
3. Sau khi có file `desk\target\release\ctdozlite.exe`, `bridge/app/connectors/ctdozlite.py` sẽ tự động ưu tiên mở bản **CitiLap Desk** này và truyền sẵn `CITILAP_BRIDGE_URL` + `CITILAP_BRIDGE_TOKEN`.
