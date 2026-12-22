# ctdozlite Extension SDK (Rust-first, Chrome/Obsidian Model)

`ctdozlite` hỗ trợ 2 tầng tiện ích mở rộng trên cùng một chuẩn `manifest.json` (`manifest_version: 1`), đặt tại `<data_dir>/extensions/<id>/`:

## Tầng 1 — Declarative Extensions (0 tiến trình, 0 MB RAM)
- **Theme Plugin (`theme.json`):** Bảng màu 28 token (Dark + Light) + hiệu ứng nền (`snowfall`, `petals`, `lanterns`, `sparks`) + trang trí lễ hội (`garland_lights`, `santa_sleigh`, `snowman`, `pine_tree`, `tet_lanterns`, `apricot_branch`, `red_envelope`, `full_moon`).
- **Quick Replies (`quick_replies.json`):** Xem mẫu tại `examples/ext-quick-replies/`.

## Tầng 2 — Sidecar App Modules (Ưu tiên thuần Rust)
- Viết bằng **Rust** (khuyên dùng — 1 file binary `./bin/<name>`, khởi động `< 5 ms`, không cần cài Python/Node) hoặc prototype bằng `python` / `node`.
- Giao tiếp với `ctdozlite` qua **JSON-RPC 2.0** (mỗi dòng 1 JSON trên `stdin`/`stdout`):
  - Host → Extension: `init`, `ui.render`, `ui.event`, `command.invoke`, `shutdown`.
  - Extension → Host (chỉ chạy khi được cấp `permissions`): `ui.update`, `host.toast`, `host.tab.badge`, `host.storage.get`, `host.storage.set`, `host.chat.draft`.
- Xem mẫu đầy đủ tại `examples/ext-telegram-tab/`.

## Kiểm tra trước khi phát hành
```bash
ctdozlite --validate-extension ./my-extension
```
Kiểm tra cú pháp `manifest.json`, độ tương phản WCAG AA (`>= 4.5`), chính sách `runtime.command`, và không có symlink/path-traversal.
