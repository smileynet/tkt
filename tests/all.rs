//! Every integration test, in one program: they run side by side and link once.
//! Run one file with `cargo test --test all FILE::`.

mod structured;
mod support;

mod ac_transfer;
mod agent_eligibility;
mod assignee;
mod audit_outcomes;
mod audit_template_content;
mod body_input;
mod cancellation;
mod capabilities;
mod close_proof;
mod config_errors;
mod config_path;
mod config_policies;
mod corpus_diagnostics;
mod creation_json;
mod debug_config;
mod deploy_skills;
mod done_report;
mod dry_run_diagnostics;
mod edit_body;
mod edit_tags;
mod extension_schema_contract;
mod feature_gate;
mod github_import;
mod hooks_install;
mod integration;
mod label_config;
mod label_namespaces;
mod lifecycle_hooks;
mod lint_backfill;
mod local_effects;
mod migration_publication;
mod mutation_hooks;
mod mutation_preview;
mod native_nudge;
mod note;
mod off_branch;
mod onboarding;
mod open;
mod parent_cli;
mod parent_validation;
mod partial_plan;
mod pending_blockers;
mod plan_projection;
mod plugin_manifests;
mod project_config;
mod query_context;
mod query_filters;
mod query_output_fields;
mod quick_start;
mod quiet_json;
mod ready_filters;
mod rebase_refs;
mod short_ids;
mod similar;
mod slug_ids;
mod status_lifecycle;
mod undo;
mod update_privacy;

#[test]
fn every_test_file_is_listed_here() {
    let listed = include_str!("all.rs");
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if let Some(module) = name.strip_suffix(".rs").filter(|module| *module != "all") {
            assert!(
                listed.lines().any(|line| line == format!("mod {module};")),
                "add `mod {module};` to tests/all.rs"
            );
        }
    }
}
