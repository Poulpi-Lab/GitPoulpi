//! `general.post_quantum_tls`: whether GitPoulpi's own HTTPS connections offer
//! the hybrid post-quantum key exchange. On by default, settable and readable
//! like every other key, live, and a bad value fails like any other boolean.

use gitpoulpi_config::{Config, LIVE_KEYS};

#[test]
fn it_is_on_by_default_and_a_config_without_the_key_keeps_it_on() {
    assert!(Config::default().general.post_quantum_tls);
    let (parsed, _) = Config::from_toml_str("[general]\nauto_prune = false\n").unwrap();
    assert!(parsed.general.post_quantum_tls);
    let (empty, _) = Config::from_toml_str("").unwrap();
    assert!(empty.general.post_quantum_tls);
}

#[test]
fn it_is_settable_by_key_and_survives_a_toml_round_trip() {
    let mut config = Config::default();
    assert_eq!(
        config.get("general.post_quantum_tls").unwrap(),
        serde_json::json!(true)
    );
    config.set("general.post_quantum_tls", "false").unwrap();
    assert!(!config.general.post_quantum_tls);
    let raw = toml::to_string_pretty(&config).unwrap();
    assert!(raw.contains("post_quantum_tls = false"), "{raw}");
    let (back, _) = Config::from_toml_str(&raw).unwrap();
    assert!(!back.general.post_quantum_tls);
    assert!(LIVE_KEYS.contains(&"general.post_quantum_tls"));
}

#[test]
fn a_value_that_is_not_a_boolean_is_refused_like_any_other_boolean() {
    assert!(Config::from_toml_str("[general]\npost_quantum_tls = \"maybe\"\n").is_err());
    assert!(Config::from_toml_str("[general]\nauto_prune = \"maybe\"\n").is_err());
    let mut config = Config::default();
    assert!(config.set("general.post_quantum_tls", "maybe").is_err());
    assert!(config.general.post_quantum_tls, "unchanged after a refusal");
}

/// Setting this key changes no other setting.
#[test]
fn it_refines_only_its_own_scope() {
    let before = toml::to_string_pretty(&Config::default()).unwrap();
    let mut config = Config::default();
    config.set("general.post_quantum_tls", "false").unwrap();
    let after = toml::to_string_pretty(&config).unwrap();
    let changed: Vec<_> = before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(
        changed,
        vec![("post_quantum_tls = true", "post_quantum_tls = false")]
    );
}
