//! Behavior through the actual WebAssembly tile runtime, not a mocked renderer.
use pitwall_extension_test::{Called, DrawOp, Harness, Paint, Session, Token};
use serde_json::{json, Value};
use std::time::Duration;
const DOT: &str = include_str!("../examples/graph.dot");
const PLAN: &str = include_str!("../examples/plan.json");
const SMALL: &str = r#"digraph {"aws_vpc.other";}"#;

#[test]
fn vector_glyphs_keep_theme_tokens_labels_and_resource_hit_regions() {
    use terraform_diagrams::icons::Glyph;
    let kinds = [
        "aws_instance",
        "aws_db_instance",
        "aws_s3_bucket",
        "aws_vpc",
        "aws_sqs_queue",
        "aws_lambda_function",
        "aws_ecs_service",
        "aws_iam_role",
        "terraform_data",
        "custom_unknown",
    ];
    let dot = format!(
        "digraph {{ {} }}",
        kinds
            .iter()
            .map(|kind| format!("\"module.icons.{kind}.example\";"))
            .collect::<String>()
    );
    let mut t = tile();
    assert!(show(&mut t, "builder", "icons", &dot).is_ok());
    let expected_paths = Glyph::Root.paths().len()
        + Glyph::Module.paths().len()
        + kinds
            .iter()
            .map(|kind| Glyph::resource(kind).paths().len())
            .sum::<usize>();
    for light in [false, true] {
        if light {
            t.light();
        }
        let canvas = t.canvas("diagram");
        assert_eq!(canvas.regions.len(), kinds.len());
        assert_eq!(
            canvas
                .ops
                .iter()
                .filter(|op| matches!(op, DrawOp::Path(_)))
                .count(),
            expected_paths
        );
        for op in &canvas.ops {
            if let DrawOp::Path(path) = op {
                assert!(
                    path.fill.is_none(),
                    "glyphs do not obscure labels or plan marks"
                );
                assert!(
                    matches!(
                        path.stroke.as_ref().map(|stroke| &stroke.color),
                        Some(Paint::Token(_))
                    ),
                    "glyphs resolve from the active theme"
                );
            }
        }
        for kind in kinds {
            let address = format!("module.icons.{kind}.example");
            let region = canvas
                .regions
                .iter()
                .find(|region| region.label == address)
                .unwrap();
            assert!(region
                .tooltip
                .as_ref()
                .unwrap()
                .contains(Glyph::resource(kind).label()));
            assert!(canvas.ops.iter().any(|op| matches!(op, DrawOp::Text(text) if text.text==kind && text.at.x==region.rect.x+12.)));
            assert!(canvas.ops.iter().any(|op| matches!(op, DrawOp::Text(text) if text.text=="example" && text.at.x==region.rect.x+42.)));
        }
    }
    t.type_into("find", "custom_unknown");
    assert!(t.canvas("diagram").ops.iter().any(|op| matches!(op, DrawOp::Path(path) if matches!(path.stroke.as_ref().map(|stroke| &stroke.color), Some(Paint::Token(Token::Text4))))));
    t.click_region("module.icons.custom_unknown.example");
    assert!(t.text_snapshot().contains("custom_unknown"));
}

#[test]
fn selecting_a_resource_distinguishes_dependencies_and_required_by_links() {
    let mut t = tile();
    let dot = r#"digraph {"module.app.aws_instance.web[0]" -> "module.net.aws_subnet.app"; "module.app.aws_instance.web[1]" -> "module.net.aws_subnet.app"; "module.net.aws_subnet.app" -> "module.net.aws_vpc.main"; "module.logs.aws_s3_bucket.logs" -> "module.net.aws_vpc.main";}"#;
    assert!(show(&mut t, "builder", "links", dot).is_ok());
    let original = format!("{:?}", t.canvas("diagram").ops);
    let scale = t.canvas("diagram").transform.scale;
    let bounds = |t: &Session| {
        t.canvas("diagram")
            .regions
            .iter()
            .map(|r| {
                (
                    r.label.clone(),
                    r.rect.x,
                    r.rect.y,
                    r.rect.width,
                    r.rect.height,
                )
            })
            .collect::<Vec<_>>()
    };
    let original_bounds = bounds(&t);
    for light in [false, true] {
        if light {
            t.light();
        }
        t.click_region("module.net.aws_subnet.app");
        let selected_canvas = t.canvas("diagram");
        let lines: Vec<_> = selected_canvas
            .ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Path(path)
                    if matches!(
                        path.stroke.as_ref().map(|s| &s.color),
                        Some(Paint::Token(Token::Text))
                    ) =>
                {
                    path.stroke.as_ref()
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            lines.len(),
            3,
            "only the selected resource's actual incident links are highlighted"
        );
        assert_eq!(
            lines.iter().filter(|line| line.dash.is_empty()).count(),
            1,
            "one outgoing dependency"
        );
        assert_eq!(
            lines.iter().filter(|line| !line.dash.is_empty()).count(),
            2,
            "two incoming required-by links"
        );
        assert_eq!(t.canvas("diagram").ops.iter().filter(|op|matches!(op,DrawOp::Path(path) if matches!(path.fill,Some(Paint::Token(Token::Text))))).count(),3);
        assert_eq!(bounds(&t), original_bounds);
        assert_eq!(t.canvas("diagram").transform.scale, scale);
        let text = t.text_snapshot();
        for label in [
            "Depends on",
            "Required by",
            "Solid highlight: depends on",
            "Dashed highlight: required by",
            "module.app.aws_instance.web",
            "module.app.aws_instance.web[1]",
            "web[0] · aws_instance",
            "web[1] · aws_instance",
            "module.net.aws_vpc.main",
        ] {
            assert!(text.contains(label), "{label}");
        }
        t.click_text("Close");
        assert_eq!(
            format!("{:?}", t.canvas("diagram").ops),
            original,
            "selection does not change topology, labels or layout"
        );
    }
}

#[test]
fn undo_clears_selection_instead_of_highlighting_another_restored_resource() {
    let mut t = tile();
    assert!(show(
        &mut t,
        "builder",
        "infra",
        r#"digraph {"aws_subnet.app" -> "aws_vpc.main";}"#
    )
    .is_ok());
    assert!(show(
        &mut t,
        "builder",
        "infra",
        r#"digraph {"aws_instance.web" -> "aws_db_instance.primary";}"#
    )
    .is_ok());
    let replacement = t.last_call().unwrap();
    t.click_region("aws_instance.web");
    assert!(t.find_text("Resource details").is_some());
    t.undo(replacement);
    assert!(t.find_text("Resource details").is_none());
    assert_eq!(
        t.canvas("diagram")
            .regions
            .iter()
            .map(|r| r.label.as_str())
            .collect::<Vec<_>>(),
        vec!["aws_subnet.app", "aws_vpc.main"]
    );
    assert!(!t.canvas("diagram").ops.iter().any(|op| matches!(op,DrawOp::Path(path) if matches!(path.stroke.as_ref().map(|s|&s.color),Some(Paint::Token(Token::Text))))));
}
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
