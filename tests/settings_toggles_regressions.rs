//! Regression tests for Settings toggles wired to chat UI (#403):
//! - `use_avatar_as_wallpaper`
//! - `quick_messages_enabled`
//! - `enable_gif_search`

use zalo_rust::gui::{
    avatar_cache_key, filter_quick_message_candidates, is_gif_search_tab_visible,
    is_quick_messages_composer_enabled, resolve_avatar_wallpaper_key,
    resolve_picker_gif_tab_active, search_gif_catalog,
};

#[test]
fn issue403_avatar_wallpaper_toggle_on_and_off() {
    let url = "https://s120-ava-talk.zadn.vn/a/b/c/12345.jpg";
    let expected = avatar_cache_key(url);
    assert!(expected.is_some(), "valid HTTPS avatar URL should produce a cache key");

    assert_eq!(
        resolve_avatar_wallpaper_key(true, false, Some(url)),
        expected,
        "when enabled with a cached avatar and no override, avatar wallpaper key must be returned"
    );
    assert_eq!(
        resolve_avatar_wallpaper_key(false, false, Some(url)),
        None,
        "when disabled, avatar wallpaper must not render"
    );
    assert_eq!(
        resolve_avatar_wallpaper_key(true, true, Some(url)),
        None,
        "when a custom wallpaper/theme scene overrides the background, avatar wallpaper must yield"
    );
    assert_eq!(
        resolve_avatar_wallpaper_key(true, false, None),
        None,
        "missing avatar URL must return None"
    );
    assert_eq!(
        resolve_avatar_wallpaper_key(true, false, Some("https://example.com/default_avatar.png")),
        None,
        "default placeholder avatar must not be used as chat wallpaper"
    );
}

#[test]
fn issue403_quick_messages_toggle_gates_composer_button_and_slash_popup() {
    assert!(is_quick_messages_composer_enabled(true));
    assert!(!is_quick_messages_composer_enabled(false));

    let saved = vec![
        "Anh/em đang bận chút, lát gọi lại nhé!".to_string(),
        "Đang trong cuộc họp, nhắn tin giúp mình nhé.".to_string(),
        "   ".to_string(),
    ];

    assert!(
        filter_quick_message_candidates(false, "/", &saved).is_empty(),
        "slash trigger must produce no candidates when quick_messages_enabled is OFF"
    );
    assert!(
        filter_quick_message_candidates(false, "/bận", &saved).is_empty(),
        "filtered slash trigger must produce no candidates when quick_messages_enabled is OFF"
    );

    let all_on = filter_quick_message_candidates(true, "/", &saved);
    assert_eq!(
        all_on.len(),
        2,
        "slash trigger must return all non-empty saved templates when ON"
    );

    let filtered = filter_quick_message_candidates(true, "  /HỌP ", &saved);
    assert_eq!(
        filtered,
        vec!["Đang trong cuộc họp, nhắn tin giúp mình nhé.".to_string()],
        "slash query must match templates case-insensitively"
    );

    assert!(
        filter_quick_message_candidates(true, "xin chào", &saved).is_empty(),
        "plain messages without leading '/' must not trigger quick-message candidates"
    );
}

#[test]
fn issue403_gif_search_toggle_gates_picker_tab_and_catalog() {
    assert!(is_gif_search_tab_visible(true));
    assert!(!is_gif_search_tab_visible(false));

    assert!(resolve_picker_gif_tab_active(true, true));
    assert!(!resolve_picker_gif_tab_active(true, false));
    assert!(
        !resolve_picker_gif_tab_active(false, true),
        "disabling GIF search must switch off an active GIF tab"
    );
    assert!(!resolve_picker_gif_tab_active(false, false));

    assert!(
        search_gif_catalog(false, "").is_empty(),
        "GIF catalog must be empty when enable_gif_search is OFF"
    );
    assert!(
        search_gif_catalog(false, "cười").is_empty(),
        "GIF keyword search must be empty when enable_gif_search is OFF"
    );

    let all_gifs = search_gif_catalog(true, "");
    assert!(
        !all_gifs.is_empty(),
        "GIF catalog must return items when enable_gif_search is ON"
    );

    let laugh_gifs = search_gif_catalog(true, "CƯỜI");
    assert!(
        !laugh_gifs.is_empty() && laugh_gifs.len() < all_gifs.len(),
        "keyword search must narrow GIF results case-insensitively"
    );
    assert!(
        laugh_gifs
            .iter()
            .all(|g| g.label.to_lowercase().contains("cười")),
        "every matched GIF label must contain the search keyword"
    );

    assert!(
        search_gif_catalog(true, "khong-ton-tai-xyz").is_empty(),
        "unmatched keyword must return an empty result set"
    );
}
