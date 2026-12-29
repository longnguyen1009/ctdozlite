//! Zalo classic emoticon codes must be shown with an emoji of the same meaning as Zalo's icon.

use zalo_rust::chat::text_emoticons_to_emoji;

#[test]
fn codes_use_an_emoji_with_the_meaning_of_the_zalo_icon() {
    let expected = [
        ("b-)", "😁"),
        (";p", "🤭"),
        (":b", "😍"),
        (";g", "😋"),
        (":;", "😎🚬"),
        ("x-)", "😏"),
        (";f", "💪"),
        (";d", "🤔"),
        (";o", "🙄"),
        (":--|", "😔"),
        ("8*", "🥺"),
        (";-s", "😡"),
        (":q", "😫"),
        (";8", "😫"),
        (";-a", "😲"),
        ("&-(", "😅"),
        (":~", "😟"),
        (":-f", "😵\u{200d}💫"),
        (":-o", "🥱"),
        (";-!", "💀"),
        ("/-bd", "🔪"),
        ("/-flag", "🇻🇳"),
        (":-|", "😰"),
        (";-x", "🤫"),
        (":t", "🤮"),
        ("/-cake", "🎂"),
        (";-d", "😊"),
        ("p-(", "🥺"),
    ];
    for (code, emoji) in expected {
        assert_eq!(text_emoticons_to_emoji(code), emoji, "code {code}");
    }
}

#[test]
fn codes_without_a_unicode_equivalent_stay_as_text() {
    for code in [":v", ":V", ":3", ":+", ";-/", ":-dig"] {
        assert_eq!(text_emoticons_to_emoji(code), code);
    }
    assert_eq!(text_emoticons_to_emoji("xin chào :v :b"), "xin chào :v 😍");
}

/// Codes that shared a match arm with a corrected code keep their own emoji.
#[test]
fn codes_split_from_a_shared_arm_are_unchanged() {
    let expected = [
        ("8-)", "😎"),
        (":o", "😮"),
        (":|", "😐"),
        ("8*)", "🤩"),
        (";!", "😨"),
        (";?", "🤔"),
        (":wipe", "😅"),
    ];
    for (code, emoji) in expected {
        assert_eq!(text_emoticons_to_emoji(code), emoji, "code {code}");
    }
}
