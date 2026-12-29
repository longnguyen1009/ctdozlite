//! Working endpoint table, taken from a live Zalo Web session (2026-10-21).
//!
//! Replaces guesswork with observed values. Every entry below answered `error_code 0`
//! during a real QR-authenticated session.

/// Service map as returned by `zpw_service_map_v3` on `chat.zalo.me`.
///
/// Note the domains are `*.chat.zalo.me`, **not** `*.zaloapp.com` — the PC bundle's
/// default table is stale for the web/QR session flavour.
pub const SERVICE_MAP_V3: &[(&str, &str)] = &[
    ("profile", "https://tt-profile-wpa.chat.zalo.me"),
    ("friend", "https://tt-friend-wpa.chat.zalo.me"),
    ("conversation", "https://tt-convers-wpa.chat.zalo.me"),
    ("chat", "https://tt-chat3-wpa.chat.zalo.me"),
    ("group", "https://tt-group-wpa.chat.zalo.me"),
    ("sticker", "https://tt-sticker-wpa.chat.zalo.me"),
    ("alias", "https://tt-alias-wpa.chat.zalo.me"),
    ("label", "https://label-wpa.chat.zalo.me"),
    ("reaction", "https://reaction.chat.zalo.me"),
    ("emoji_status", "https://emoji-status.chat.zalo.me"),
    ("zcloud", "https://zcld.chat.zalo.me"),
    ("file", "https://tt-files-wpa.chat.zalo.me"),
    ("voice_call", VOICE_CALL),
    ("zwid", ZWID),
    ("sync_action", SYNC_ACTION),
];

/// Primary host for `/api/voicecall/*` signaling endpoints.
pub const VOICE_CALL: &str = "https://voicecall-wpa.chat.zalo.me";

/// Fallback host for `/api/voicecall/*` when [`VOICE_CALL`] encounters transient transport failures.
pub const VOICE_CALL_FALLBACK: &str = "https://voicecall-wpa.zaloapp.com";

/// Host for `/api/znoise` (`cmd 12390`) ID resolution during Sync V2.
pub const ZWID: &str = "https://zwid.api.zalo.me";

/// Fallback host for `/api/sync_action/media` (`cmd 16213`) when `zpw_service_map_v3.sync_action`
/// is absent.
pub const SYNC_ACTION: &str = "https://syncaction-wpa.chat.zalo.me";

/// `zpw_ctrs_new[0]` — conversation control plane.
pub const CONVERS_CTL: &str = "https://p5-ctl-chat.zaloapp.com";

/// `zpw_chts_new[0]` — message plane.
pub const MSG_CHAT: &str = "https://p5-msg-chat.zaloapp.com";

/// Auth host for `reqqr` / password login.
pub const AUTH: &str = "https://wpa.zaloapp.com";

/// Base host that serves `getServerInfo` for an authenticated web session.
pub const WPA_CHAT: &str = "https://wpa.chat.zalo.me";

/// Default web Referer header expected by Zalo CDN and attachment endpoints.
pub const CHAT_REFERER: &str = "https://chat.zalo.me/";

/// Group board (pinned messages / notes / reminders). Zalo PC resolves this through
/// `apiGroupBoard = https://groupboard-wpa.api.${domain}`; web sessions answer on the
/// `chat.zalo.me` flavour, which is what the live capture came from (`friendboard-wpa.chat.zalo.me`).
pub const GROUP_BOARD: &str = "https://groupboard-wpa.chat.zalo.me";

/// Friend board (pinned messages in a 1-1 chat). Confirmed by a live Zalo Web capture:
/// `GET https://friendboard-wpa.chat.zalo.me/api/friendboard/create?...&params=<AES>`.
pub const FRIEND_BOARD: &str = "https://friendboard-wpa.chat.zalo.me";

/// Legacy board host (`apiBoardDomain`); kept as a fallback for `/api/board/pin`.
pub const BOARD: &str = "https://board-wpa.chat.zalo.me";

/// Base URL for OpenStreetMap raster Slippy Map tiles (`/{z}/{x}/{y}.png`).
pub const OSM_TILE_BASE: &str = "https://tile.openstreetmap.org";

/// Base URL for OpenStreetMap web viewer links.
pub const OSM_VIEW_BASE: &str = "https://www.openstreetmap.org";

/// Base URL for Google Maps web viewer links.
pub const GOOGLE_MAPS_BASE: &str = "https://www.google.com/maps";

/// Look up a service domain by key.
pub fn service(key: &str) -> Option<&'static str> {
    SERVICE_MAP_V3
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
}

/// Trusted Zalo domain suffixes a download may *start* on and that may receive session
/// cookies. This list gates the initial URL (chosen by the message/sender) and cookie
/// attachment only; redirect hops are validated by form instead, because Zalo keeps
/// moving storage between CDN domains (`dlfl.vn` -> `flchat.vn`, #436).
/// `zdn.vn` serves the photo/file CDN (`photo-stal-*`, `f*-zfcloud-*`); its storage siblings
/// `dlfl.vn`/`dlfl.me` (`file-stal-*`) and `dlmd.me` (`video-stal-*`) serve incoming
/// file/video attachments and resolve into the same Zalo serving ranges (#363).
const TRUSTED_ZALO_SUFFIXES: &[&str] = &[
    "zalo.me",
    "zdn.vn",
    "zadn.vn",
    "zaloapp.com",
    "dlfl.vn",
    "dlfl.me",
    "dlmd.me",
];

/// Maximum number of validated HTTPS redirect hops allowed for one download.
const MAX_TRUSTED_REDIRECTS: usize = 5;

/// Return whether a normalized lowercase DNS hostname matches a trusted Zalo suffix
/// (exact match or subdomain boundary).
fn host_matches_trusted_zalo_suffix(host: &str) -> bool {
    TRUSTED_ZALO_SUFFIXES.iter().any(|suffix| {
        host == *suffix
            || (host.len() > suffix.len() + 1
                && host.ends_with(suffix)
                && host.as_bytes()[host.len() - suffix.len() - 1] == b'.')
    })
}

/// Return the normalized lowercase DNS host when `parsed` has the exact form a download
/// may ever touch: `https`, `Host::Domain(_)` (rejects IPv4/IPv6 literals), empty
/// userinfo, and default or explicit port 443. The host itself is not checked here.
fn https_domain_host(parsed: &reqwest::Url) -> Option<String> {
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !matches!(parsed.port(), None | Some(443))
    {
        return None;
    }
    let domain = parsed.domain()?;
    let host = domain.to_ascii_lowercase();
    if host.is_empty() || host.starts_with('.') || host.ends_with('.') || host.contains("..") {
        return None;
    }
    Some(host)
}

/// Validate a parsed `reqwest::Url` against the trusted Zalo HTTPS domain allowlist:
/// the strict host form above plus a trusted Zalo host suffix. Used for the initial,
/// sender-chosen download URL and for deciding cookie eligibility.
fn is_trusted_zalo_parsed_url(parsed: &reqwest::Url) -> bool {
    https_domain_host(parsed).is_some_and(|host| host_matches_trusted_zalo_suffix(&host))
}

/// Return whether `url` is a trusted HTTPS Zalo download URL (`*.zalo.me`, `*.zdn.vn`,
/// `*.zadn.vn`, `*.zaloapp.com`, `*.dlfl.vn`, `*.dlfl.me`, `*.dlmd.me`, exact or subdomain)
/// safe for authenticated sync/backup downloads.
pub fn is_trusted_zalo_download_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return false;
    };
    is_trusted_zalo_parsed_url(&parsed)
}

/// Describe why `url` fails the trusted-download allowlist as
/// `host=<redacted-host> category=<scheme|userinfo|port|host|invalid>`, returning
/// `None` when the URL is trusted. Only the parsed domain is included — never the
/// path, query, userinfo values or any token — so the diagnostic is safe to surface
/// in user-facing errors and logs (#363).
pub fn trusted_download_rejection_diagnostic(url: &str) -> Option<String> {
    if is_trusted_zalo_download_url(url) {
        return None;
    }
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Some("host=<invalid> category=invalid".to_string());
    }
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return Some("host=<invalid> category=invalid".to_string());
    };
    let host = match parsed.domain() {
        Some(domain) => domain.to_ascii_lowercase(),
        None if parsed.host_str().is_some() => "<ip-literal>".to_string(),
        None => "<no-host>".to_string(),
    };
    let category = if parsed.scheme() != "https" {
        "scheme"
    } else if !parsed.username().is_empty() || parsed.password().is_some() {
        "userinfo"
    } else if !matches!(parsed.port(), None | Some(443)) {
        "port"
    } else {
        "host"
    };
    Some(format!("host={host} category={category}"))
}

/// Return whether `url` points to a trusted HTTPS Zalo host eligible to receive session cookies
/// (`zpw_sek` / `zpw_uin`).
pub fn is_trusted_zalo_cookie_host(url: &str) -> bool {
    is_trusted_zalo_download_url(url)
}

/// What a redirect policy may do with one 30x hop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedirectDecision {
    /// Follow the hop: it has the valid HTTPS host form and the hop budget remains.
    Follow,
    /// Refuse: following would exceed [`MAX_TRUSTED_REDIRECTS`] hops.
    TooManyRedirects,
    /// Refuse: the target downgrades to HTTP, carries userinfo, uses a non-443 port,
    /// or is not a DNS host at all.
    InvalidRedirect,
}

/// Decide one redirect hop by form only, never by domain suffix (#436). The initial URL
/// has already passed [`is_trusted_zalo_download_url`]; from there the server picks the
/// hops and Zalo rotates storage CDN domains (`dlfl.vn` -> `flchat.vn`) without notice.
/// Session cookies stay protected by the cookie jar's domain matching: `zpw_sek` is only
/// seeded for API/service domains, so it is never sent to a new CDN host.
pub fn redirect_decision(url: &reqwest::Url, previous_count: usize) -> RedirectDecision {
    if previous_count >= MAX_TRUSTED_REDIRECTS {
        RedirectDecision::TooManyRedirects
    } else if https_domain_host(url).is_some() {
        RedirectDecision::Follow
    } else {
        RedirectDecision::InvalidRedirect
    }
}

/// Diagnostic for a redirect hop that is followable by form but leaves the trusted
/// suffix list, as `host=<domain> category=redirect-outside-allowlist`. Only the parsed
/// domain is included — never path, query, userinfo or tokens — so it is safe to log;
/// `None` for trusted suffixes and for hops [`redirect_decision`] would refuse anyway.
pub fn redirect_outside_allowlist_diagnostic(url: &reqwest::Url) -> Option<String> {
    let host = https_domain_host(url)?;
    if host_matches_trusted_zalo_suffix(&host) {
        return None;
    }
    Some(format!("host={host} category=redirect-outside-allowlist"))
}

/// Build a `reqwest` redirect policy for downloads whose initial URL already passed
/// [`is_trusted_zalo_download_url`]. Hops are followed by form (see
/// [`redirect_decision`]) instead of by suffix, capped at
/// [`MAX_TRUSTED_REDIRECTS`] hops, so a Zalo CDN rename cannot break downloads;
/// hops outside the trusted suffix list are logged host-only for audit (#436).
pub fn download_redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        match redirect_decision(attempt.url(), attempt.previous().len()) {
            RedirectDecision::Follow => {
                if let Some(diagnostic) = redirect_outside_allowlist_diagnostic(attempt.url()) {
                    crate::logger::log_sync(&format!(
                        "download redirect outside trusted allowlist: {diagnostic}"
                    ));
                }
                attempt.follow()
            }
            RedirectDecision::TooManyRedirects => attempt.error("too many redirects"),
            RedirectDecision::InvalidRedirect => {
                attempt.error("redirect to non-https or malformed host refused")
            }
        }
    })
}

/// Build a `reqwest` redirect policy that refuses all 30x redirects.
pub fn no_redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::none()
}
