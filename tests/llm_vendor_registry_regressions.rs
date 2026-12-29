//! Vendor registry shortcuts: lookup, env key convention, starter models.

use zalo_rust::llm::{env_key_for_provider, list_models, vendor_def};

#[test]
fn atlascloud_vendor_is_registered() {
    let v = vendor_def("atlascloud").expect("atlascloud must be in VENDOR_REGISTRY");
    assert_eq!(v.base_url, "https://api.atlascloud.ai/v1");
    assert_eq!(v.env_key, "ATLASCLOUD_API_KEY");
    assert!(v.models.contains(&"deepseek-ai/deepseek-v4-flash"));
}

#[test]
fn atlascloud_lookup_is_case_insensitive_and_has_env_key() {
    assert!(vendor_def("  AtlasCloud ").is_some());
    assert_eq!(
        env_key_for_provider("atlascloud").as_deref(),
        Some("ATLASCLOUD_API_KEY")
    );
}

#[test]
fn atlascloud_starter_models_are_listed() {
    let all = list_models();
    assert!(all.iter().any(|(disp, _url, id)| {
        disp == "atlascloud/deepseek-ai/deepseek-v4-flash" && id == "deepseek-ai/deepseek-v4-flash"
    }));
}

#[test]
fn martllm_vendor_is_registered() {
    let v = vendor_def("martllm").expect("martllm must be in VENDOR_REGISTRY");
    assert_eq!(v.base_url, "https://api.martllm.com/v1");
    assert_eq!(v.env_key, "MARTLLM_API_KEY");
    assert!(v.models.contains(&"deepseek/deepseek-v4-flash"));
}

#[test]
fn martllm_lookup_is_case_insensitive_and_has_env_key() {
    assert!(vendor_def("  MartLLM ").is_some());
    assert_eq!(
        env_key_for_provider("martllm").as_deref(),
        Some("MARTLLM_API_KEY")
    );
}

#[test]
fn martllm_starter_models_are_listed() {
    let all = list_models();
    assert!(all.iter().any(|(disp, _url, id)| {
        disp == "martllm/deepseek/deepseek-v4-flash" && id == "deepseek/deepseek-v4-flash"
    }));
}

#[test]
fn resolve_key_for_prefers_vendor_env_key() {
    std::env::set_var("MARTLLM_API_KEY", "ull_test_key");
    let (key, src) = zalo_rust::auth::resolve_key_for("", Some("MARTLLM_API_KEY"));
    std::env::remove_var("MARTLLM_API_KEY");
    assert_eq!(key, "ull_test_key");
    assert!(matches!(src, zalo_rust::auth::KeySource::Env));
}
