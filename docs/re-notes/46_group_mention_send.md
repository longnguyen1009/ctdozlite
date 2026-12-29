# Group `@mention` Send Protocol (`/api/group/mention`, `/api/group/quote`, `/api/group/sendlink`)

## Reference

Verified against the Zalo Web client protocol (`zca-js/src/apis/sendMessage.ts`, `handleMentions` + `handleMessage`) and cross-checked with `ctdozlite`'s existing Sync V2 / incoming parser (`docs/re-notes/45_phone_sync_v2_protocol.md`, `src/unread.rs`, `src/gui/messages.rs`).

## Wire Format

1. **`mentionInfo` payload (JSON-encoded string inside encrypted `params`):**
   ```json
   [
     { "pos": 0, "uid": "-1", "len": 4, "type": 1 },
     { "pos": 5, "uid": "1000000001", "len": 8, "type": 0 }
   ]
   ```
   - `pos`: 0-based UTF-16 code unit offset of `@...` inside the post-RTF-strip `message` string.
   - `len`: UTF-16 code unit length of the mention token including the leading `@`.
   - `uid`: target member UID, or `"-1"` (`MENTION_ALL_UID`) for `@All`.
   - `type`: `1` when `uid == "-1"` (`@All`), `0` for individual members.
   - Invariant: `pos + len <= message.encode_utf16().count()` and `sum(len) <= message.encode_utf16().count()`.

2. **Group endpoints (reusing existing `Session::encoded_params` and `domains.group`):**
   - **Plain group message with mentions:** `POST {domains.group}/api/group/mention?{common}`
     - Fields: `grid`, `message`, `clientId`, `mentionInfo` (JSON string), `imei`, `visibility: 0`, `ttl: 0`, plus optional `textProperties`.
   - **Plain group message without mentions:** unchanged `POST {domains.group}/api/group/sendmsg?{common}`.
   - **Group quote reply with mentions:** `POST {domains.group}/api/group/quote?{common}`
     - Adds optional `mentionInfo` (JSON string) to existing quote payload.
   - **Group link with mentions:** `POST {domains.group}/api/group/sendlink?{common}`
     - Replaces hardcoded `"mentionInfo": "[]"` with the serialized `mentionInfo` JSON string when mentions are present.

3. **Cipher & signing:** Unchanged (`Session::encoded_params(&body)`).
