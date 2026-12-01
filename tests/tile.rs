//! Behavior through the actual WebAssembly tile runtime, not a mocked renderer.
use pitwall_extension_test::{Called, DrawOp, Harness, Session};
use serde_json::{json, Value};
use std::time::Duration;
const DOT: &str = include_str!("../examples/graph.dot");
const PLAN: &str = include_str!("../examples/plan.json");
const SMALL: &str = r#"digraph {"aws_vpc.other";}"#;
fn tile() -> Session {
    let mut t = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .project("example")
        .open("main");
    t.resize("main", 1000., 700.);
    t
}
fn show(t: &mut Session, agent: &str, item: &str, dot: &str) -> Called {
    t.call(agent, Some("show"), Some(item), json!({"dot":dot}))
}
fn drawn(t: &Session) -> Vec<String> {
    t.canvas("diagram")
        .ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect()
}
#[test]
fn example_is_clickable_zoomable_searchable_and_clearable() {
    let mut t = tile();
    t.click_key("empty");
    assert_eq!(t.canvas("diagram").regions.len(), 7);
    let text = drawn(&t);
    assert!(text.iter().any(|s| s == "module.app"));
    assert!(text.iter().any(|s| s == "Replace"));
    let original = t.canvas("diagram").transform;
    t.click_text("+");
    assert!(t.canvas("diagram").transform.scale > original.scale);
    t.click_text("Fit");
    assert!((t.canvas("diagram").transform.scale - original.scale).abs() < 0.001);
    t.click_region("module.app.aws_instance.web[0]");
    assert!(t.find_text("Resource details").is_some());
    assert!(t.text_snapshot().contains("module.network.aws_subnet.app"));
    let before = format!("{:?}", t.canvas("diagram").ops);
    t.type_into("find", "retired");
    assert_eq!(t.field_text("find"), "retired");
    assert_ne!(
        format!("{:?}", t.canvas("diagram").ops),
        before,
        "search changes the graph's visible highlighting"
    );
    t.type_into("find", "");
    assert_eq!(format!("{:?}", t.canvas("diagram").ops), before);
    t.click_text("Close");
    t.resize("main", 360., 650.).light();
    assert_eq!(t.canvas("diagram").regions.len(), 7);
    t.click_text("Clear");
    assert!(t
        .text_snapshot()
        .contains("Terraform, drawn beside your work"));
    let stored: Value = t.stored_json("diagrams").unwrap();
    assert_eq!(stored.as_object().unwrap().len(), 0);
}
#[test]
fn bad_import_is_atomic_and_agents_cannot_replace_each_others_items() {
    let mut t = tile();
    assert!(show(&mut t, "builder", "infra", DOT).is_ok());
    let first = t.canvas("diagram").regions.len();
    assert!(!show(&mut t, "builder", "infra", "digraph { broken ->").is_ok());
    assert_eq!(t.canvas("diagram").regions.len(), first);
    assert!(show(&mut t, "reviewer", "infra", SMALL).is_ok());
    let stored: Value = t.stored_json("diagrams").unwrap();
    assert_eq!(stored.as_object().unwrap().len(), 2);
    assert!(stored.get("builder/infra").is_some());
    assert!(stored.get("reviewer/infra").is_some());
    let origin = t.last_call().unwrap();
    t.undo(origin);
    let stored: Value = t.stored_json("diagrams").unwrap();
    assert_eq!(stored.as_object().unwrap().len(), 1);
    assert_eq!(t.canvas("diagram").regions.len(), first);
    assert!(show(&mut t, "builder", "infra", SMALL).is_ok());
    let changed = t.last_call().unwrap();
    assert_eq!(t.canvas("diagram").regions.len(), 1);
    t.undo(changed);
    assert_eq!(t.canvas("diagram").regions.len(), first);
}
#[test]
fn project_import_requires_grant_and_only_sanitized_plan_data_is_saved() {
    let secret = "fixture-sensitive-value-not-for-storage";
    let plan=PLAN.replace("\"actions\":[\"update\"]",&format!("\"actions\":[\"update\"],\"before\":{{\"password\":\"{secret}\"}},\"after\":{{\"password\":\"{secret}\"}},\"after_sensitive\":{{\"password\":true}}"));
    let mut t = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .project("example")
        .project_file("infra/graph.dot", DOT)
        .project_file("infra/plan.json", plan.as_str())
        .open("main");
    let input = json!({"title":"Example infra","graph_path":"infra/graph.dot","plan_path":"infra/plan.json"});
    let denied = t.call("builder", Some("show"), Some("infra"), input.clone());
    assert!(!denied.is_ok());
    assert!(denied.text().contains("Read project files"));
    t.grant("files.read");
    assert!(t
        .call("builder", Some("show"), Some("infra"), input)
        .is_ok());
    assert_eq!(t.canvas("diagram").regions.len(), 7);
    t.click_region("module.data.aws_db_instance.retired");
    assert!(t.text_snapshot().contains("Plan-only resource"));
    assert!(!t.text_snapshot().contains(secret));
    assert!(!t.log_text().contains(secret));
    let stored = t.stored("diagrams").unwrap();
    assert!(!String::from_utf8(stored).unwrap().contains(secret));
    t.restart();
    assert_eq!(t.canvas("diagram").regions.len(), 7);
}
#[test]
fn user_import_takes_ownership_and_failed_reload_keeps_old_diagram() {
    let mut t = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .project("example")
        .grant("files.read")
        .project_file("graph.dot", SMALL)
        .open("main");
    assert!(show(&mut t, "builder", "infra", DOT).is_ok());
    t.click_text("Import")
        .type_into("graph-path", "missing.dot")
        .click_text("Import files");
    assert_eq!(t.canvas("diagram").regions.len(), 5);
    t.type_into("graph-path", "graph.dot")
        .click_text("Import files");
    assert_eq!(t.canvas("diagram").regions.len(), 1);
    let rejected = show(&mut t, "builder", "infra", DOT);
    assert!(
        !rejected.is_ok(),
        "agent must not replace the user's imported diagram: {rejected:?}"
    );
    assert_eq!(t.canvas("diagram").regions.len(), 1);
    t.click_text("Import")
        .type_into("graph-path", "../outside.dot")
        .click_text("Import files");
    assert_eq!(t.canvas("diagram").regions.len(), 1);
    assert!(t.text_snapshot().contains("project-relative"));
}
#[test]
fn input_versions_errors_and_append_do_not_replace_current_graph() {
    let mut t = Harness::build(env!("CARGO_MANIFEST_DIR"))
        .project("example")
        .grant("files.read")
        .project_file(
            "future.json",
            r#"{"format_version":"2.0","resource_changes":[]}"#,
        )
        .open("main");
    assert!(show(&mut t, "builder", "infra", DOT).is_ok());
    let bad = t.call(
        "builder",
        Some("show"),
        Some("infra"),
        json!({"dot":DOT,"plan_path":"future.json"}),
    );
    assert!(!bad.is_ok());
    assert!(bad.text().contains("major version"));
    assert_eq!(t.canvas("diagram").regions.len(), 5);
    let append = t.call_append("builder", "show", "infra", json!({"dot":SMALL}));
    assert!(!append.is_ok());
    t.advance(Duration::from_secs(11));
    let bad = t.call(
        "builder",
        Some("show"),
        Some("infra"),
        json!({"dot":DOT,"graph_path":"graph.dot"}),
    );
    assert!(!bad.is_ok());
    assert_eq!(t.canvas("diagram").regions.len(), 5);
}

#[test]
fn metadata_permission_changes_do_not_discard_inline_graphs_and_project_moves_hide_them() {
    let mut t = tile();
    assert!(show(&mut t, "builder", "infra", DOT).is_ok());
    t.grant("files.read");
    assert_eq!(t.canvas("diagram").regions.len(), 5);
    t.revoke("files.read");
    assert_eq!(t.canvas("diagram").regions.len(), 5);
    t.move_to_project("main", Some("other"));
    assert!(t
        .text_snapshot()
        .contains("Terraform, drawn beside your work"));
    assert!(!t.text_snapshot().contains("aws_vpc.main"));
}
#[test]
fn agent_file_transport_is_dot_only_and_a_bounded_larger_graph_fits_the_runtime() {
    let mut t = tile();
    let result = t.call_from_file(
        "builder",
        "show",
        Some("from-file"),
        json!({"title":"From file"}),
        DOT,
    );
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(t.canvas("diagram").regions.len(), 5);
    let mut source = String::from("digraph {");
    for i in 0..80 {
        source += &format!("\"aws_vpc.v{i}\";");
        if i > 0 {
            source += &format!("\"aws_vpc.v{i}\" -> \"aws_vpc.v{}\";", i - 1);
        }
    }
    source.push('}');
    assert!(show(&mut t, "builder", "larger", &source).is_ok());
    assert_eq!(t.canvas("diagram").regions.len(), 80);
    assert!(
        t.canvas("diagram").transform.scale < 0.1,
        "Fit must fit a long graph, not clamp it at the SDK's default zoom floor"
    );
    t.press("+");
    t.press("f");
}
