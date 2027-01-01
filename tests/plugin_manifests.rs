//! Plugin manifests must carry the crate version.
//!
//! Claude Code caches a plugin by its `version`, so a manifest left behind on a
//! release means installed users never receive the update. cargo-release bumps
//! all manifests (`pre-release-replacements` in release.toml); this test fails
//! if any manifest drifts from Cargo.toml.

use std::path::Path;

#[test]
fn claude_project_layout_is_catalog_compatible() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        !root.join("CLAUDE.md").exists(),
        "root CLAUDE.md triggers strict plugin validation warnings"
    );
    assert_eq!(
        std::fs::read_to_string(root.join(".claude/CLAUDE.md"))
            .unwrap()
            .trim(),
        "@../AGENTS.md"
    );
    let png = std::fs::read(root.join(".claude-plugin/icon.png")).unwrap();
    assert!(png.len() >= 24 && &png[..8] == b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert!(width == height && (512..=2048).contains(&width));
}

fn manifest_version(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let json: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    json["version"]
        .as_str()
        .unwrap_or_else(|| panic!("{} has no string \"version\"", path.display()))
        .to_string()
}

#[test]
fn claude_plugin_version_matches_crate() {
    assert_eq!(
        manifest_version(".claude-plugin/plugin.json"),
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn no_competing_root_plugin_manifest_and_explicit_skills() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        !root.join("plugin.json").exists(),
        "root plugin.json was retired (#287); .claude-plugin/plugin.json is the single source and agy builds dist/agy-plugin/plugin.json from it"
    );
    let text = std::fs::read_to_string(root.join(".claude-plugin/plugin.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let skills = json["skills"]
        .as_array()
        .expect(".claude-plugin/plugin.json must declare explicit \"skills\" array");
    assert!(
        skills.iter().any(|v| v.as_str() == Some("./skills")),
        ".claude-plugin/plugin.json skills must explicitly include \"./skills\""
    );
}

#[test]
fn codex_plugin_version_matches_crate() {
    assert_eq!(
        manifest_version(".codex-plugin/plugin.json"),
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn kimi_plugin_version_matches_crate() {
    assert_eq!(
        manifest_version(".kimi-plugin/kimi.plugin.json"),
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn qwen_extension_version_matches_crate() {
    assert_eq!(
        manifest_version("qwen-extension.json"),
        env!("CARGO_PKG_VERSION")
    );
}

/// Without a `contextFileName`, Qwen loads the root AGENTS.md (contributor
/// guidance) into every user's sessions.
#[test]
fn qwen_extension_names_its_own_context_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("qwen-extension.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["contextFileName"].as_str(), Some("QWEN.md"));
    assert!(root.join("QWEN.md").is_file());
}
