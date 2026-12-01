use serde_json::json;
use terraform_diagrams::{
    dot,
    icons::Glyph,
    layout,
    model::{Action, Address, Diagram, MAX_RESOURCES},
};

const SIMPLE: &str = r#"digraph G { "aws_subnet.app" -> "aws_vpc.main"; }"#;

#[test]
fn resource_glyphs_are_provider_neutral_and_conservative() {
    let cases = [
        ("aws_instance", Glyph::Compute),
        ("google_compute_instance", Glyph::Compute),
        ("azurerm_linux_virtual_machine", Glyph::Compute),
        ("aws_db_instance", Glyph::Database),
        ("google_sql_database", Glyph::Database),
        ("azurerm_postgresql_flexible_server", Glyph::Database),
        ("aws_s3_bucket", Glyph::Storage),
        ("google_storage_bucket", Glyph::Storage),
        ("azurerm_storage_account", Glyph::Storage),
        ("aws_vpc", Glyph::Network),
        ("google_compute_network", Glyph::Network),
        ("kubernetes_service_v1", Glyph::Network),
        ("aws_sqs_queue", Glyph::Queue),
        ("google_pubsub_topic", Glyph::Queue),
        ("azurerm_storage_queue", Glyph::Queue), // beats the broader storage family
        ("aws_lambda_function", Glyph::Function),
        ("google_cloudfunctions2_function", Glyph::Function),
        ("aws_ecs_service", Glyph::Container),
        ("kubernetes_deployment_v1", Glyph::Container),
        ("helm_release", Glyph::Container),
        ("kubernetes_service_account_v1", Glyph::Identity),
        ("aws_iam_role", Glyph::Identity),
        ("kubernetes_config_map_v1", Glyph::Config),
        ("terraform_data", Glyph::Config),
    ];
    for (kind, expected) in cases {
        assert_eq!(Glyph::resource(kind), expected, "{kind}");
        assert_eq!(
            Glyph::resource(&format!("data.{kind}")),
            expected,
            "data.{kind}"
        );
    }
    for kind in [
        "custom_database",
        "vendor_compute_node",
        "aws_unknown_resource",
        "",
        "data.custom_network",
    ] {
        assert_eq!(Glyph::resource(kind), Glyph::Resource, "{kind}");
    }
}

#[test]
fn icon_geometry_is_distinct_bounded_and_small_at_every_canvas_scale() {
    let glyphs = [
        Glyph::Root,
        Glyph::Module,
        Glyph::Compute,
        Glyph::Database,
        Glyph::Storage,
        Glyph::Network,
        Glyph::Queue,
        Glyph::Function,
        Glyph::Container,
        Glyph::Identity,
        Glyph::Config,
        Glyph::Resource,
    ];
    for (i, glyph) in glyphs.iter().enumerate() {
        assert!(!glyph.paths().is_empty() && glyph.paths().len() <= 10);
        for path in glyph.paths() {
            assert!(path.len() >= 2);
            for &(x, y) in *path {
                assert!(
                    x.is_finite()
                        && y.is_finite()
                        && (1. ..=23.).contains(&x)
                        && (1. ..=23.).contains(&y)
                );
                for zoom in [0.03_f32, 0.25, 1., 8.] {
                    assert!(x * zoom >= 0. && x * zoom <= 24. * zoom);
                    assert!(y * zoom >= 0. && y * zoom <= 24. * zoom);
                }
            }
        }
        for other in glyphs.iter().skip(i + 1) {
            assert_ne!(
                glyph.paths(),
                other.paths(),
                "{glyph:?} and {other:?} must remain distinguishable"
            );
        }
    }
}

#[test]
fn connection_rounding_and_arrowheads_preserve_supplied_endpoints() {
    use terraform_diagrams::connections::route;
    let r = route(&[(0., 0.), (100., 0.), (100., 0.), (100., 100.)]).unwrap();
    assert_eq!(r.start, (0., 0.));
    assert_eq!(r.end, (100., 100.));
    assert_eq!(r.arrow[0], r.end);
    assert_eq!(r.bends.len(), 1);
    assert_eq!(r.bends[0].before, (94., 0.));
    assert_eq!(r.bends[0].at, (100., 0.));
    assert_eq!(r.bends[0].after, (100., 6.));
    for points in [
        vec![(0., 0.), (0.2, 0.)],
        vec![(30., 70.), (10., 50.), (10., 50.)],
        vec![(0., 0.), (3., 0.), (3., 2.), (7., 2.)],
        vec![(0., 0.), (10., 0.), (10.0001, 0.)],
    ] {
        let r = route(&points).unwrap();
        assert_eq!(r.start, points[0]);
        assert_eq!(r.end, *points.last().unwrap());
        assert_eq!(r.arrow[0], r.end);
        let previous = *points.iter().rev().find(|&&point| point != r.end).unwrap();
        let direction = (r.end.0 - previous.0, r.end.1 - previous.1);
        let base = (
            (r.arrow[1].0 + r.arrow[2].0) / 2.,
            (r.arrow[1].1 + r.arrow[2].1) / 2.,
        );
        assert!(
            (r.end.0 - base.0) * direction.0 + (r.end.1 - base.1) * direction.1 > 0.,
            "the tip must point toward the dependency"
        );
        assert!(r.arrow.iter().all(|(x, y)| x.is_finite() && y.is_finite()));
    }
    let tight = route(&[(0., 0.), (3., 0.), (3., 2.), (7., 2.)]).unwrap();
    assert!(
        tight.bends[0].after.1 < tight.bends[1].before.1,
        "adjacent rounded corners must not cross"
    );
    for invalid in [
        vec![],
        vec![(1., 1.)],
        vec![(1., 1.), (1., 1.)],
        vec![(f32::NAN, 0.), (1., 1.)],
        vec![(-f32::MAX, 0.), (f32::MAX, 0.)],
    ] {
        assert!(route(&invalid).is_none());
    }
}

#[test]
fn laid_out_links_and_selection_keep_resource_to_dependency_direction() {
    use terraform_diagrams::connections::{route, Emphasis};
    let graph=Diagram::build("Edges",r#"digraph {"module.app.aws_instance.web" -> "module.net.aws_subnet.app"; "module.net.aws_subnet.app" -> "module.net.aws_vpc.main"; "module.net.aws_vpc.main" -> "module.app.aws_instance.web";}"#,None).unwrap();
    let drawing = layout::place(&graph);
    assert_eq!(drawing.placed.edges.len(), graph.edges.len());
    for (placed, &(from, to)) in drawing.placed.edges.iter().zip(&graph.edges) {
        let points: Vec<_> = placed
            .points
            .iter()
            .map(|p| (p.x as f32, p.y as f32))
            .collect();
        let r = route(&points).unwrap();
        let contains = |point: (f32, f32), rect: &c4_tile::layout::Rect| {
            point.0 as f64 >= rect.x - 0.01
                && point.0 as f64 <= rect.x + rect.w + 0.01
                && point.1 as f64 >= rect.y - 0.01
                && point.1 as f64 <= rect.y + rect.h + 0.01
        };
        assert!(contains(r.start, &drawing.placed.nodes[from]));
        assert!(contains(r.arrow[0], &drawing.placed.nodes[to]));
        assert_eq!(Emphasis::for_edge((from, to), None), Emphasis::Normal);
        assert_eq!(
            Emphasis::for_edge((from, to), Some(from)),
            Emphasis::DependsOn
        );
        assert_eq!(
            Emphasis::for_edge((from, to), Some(to)),
            Emphasis::RequiredBy
        );
        assert_eq!(
            Emphasis::for_edge((from, to), Some(usize::MAX)),
            Emphasis::Dimmed
        );
    }
}
#[test]
fn reads_terraform_dot_subgraphs_attributes_comments_chains_and_escapes() {
    let parsed = dot::parse(
        r#"strict digraph "G" {
        // Terraform styles do not change the topology.
        rankdir = "RL";
        node [shape=rect, fontname="sans-serif"];
        subgraph "cluster_module.app" { label="module.app";
            "module.app.aws_instance.web[\"blue.zone\"]" [label="web", tooltip="not retained"];
        }
        /* dependency chain */
        "module.app.aws_instance.web[\"blue.zone\"]" -> "aws_subnet.app" -> "aws_vpc.main";
    }"#,
    )
    .unwrap();
    assert_eq!(parsed.nodes.len(), 3);
    assert_eq!(parsed.edges.len(), 2);
    assert!(parsed
        .nodes
        .contains("module.app.aws_instance.web[\"blue.zone\"]"));
}
#[test]
fn malformed_and_operational_dot_is_rejected_without_echoing_payload() {
    for source in [
        "digraph G {",
        r#"digraph {"aws_vpc.main" -> }"#,
        r#"digraph {"aws_vpc.main" [label="x"}"#,
        "digraph { /*",
        r#"digraph {"[root] provider[secret]";}"#,
        "graph { a -- b }",
    ] {
        let error = dot::parse(source).unwrap_err();
        assert!(error.line >= 1 && error.column >= 1);
        assert!(!error.to_string().contains("secret"));
    }
}
#[test]
fn addresses_keep_module_instances_and_remove_indexes_only_for_matching() {
    let a = Address::parse("module.web[\"eu.west\"].module.api[0].aws_instance.worker[\"blue\"]")
        .unwrap();
    assert_eq!(a.module, "module.web[\"eu.west\"].module.api[0]");
    assert_eq!(
        a.static_address,
        "module.web.module.api.aws_instance.worker"
    );
    assert_eq!(a.name, "worker[\"blue\"]");
    assert_eq!(
        Address::parse("data.aws_ami.ubuntu").unwrap().kind,
        "data.aws_ami"
    );
    for bad in [
        "module.app",
        "aws_vpc",
        "aws_vpc.main[-1]",
        "aws_vpc.main[true]",
        "aws_vpc.main[0][1]",
        "aws_vpc.main.secret",
        "aws_vpc.main\n",
    ] {
        assert!(Address::parse(bad).is_none(), "{bad}");
    }
}
#[test]
fn plan_expands_instances_and_retains_disconnected_destroyed_resources() {
    let diagram = Diagram::build(
        "Example",
        include_str!("../examples/graph.dot"),
        Some(include_str!("../examples/plan.json")),
    )
    .unwrap();
    assert_eq!(diagram.resources.len(), 7);
    assert_eq!(diagram.edges.len(), 7);
    let retired = diagram
        .resources
        .iter()
        .find(|r| r.name == "retired")
        .unwrap();
    assert_eq!(retired.action, Action::Destroy);
    assert!(!retired.in_graph);
    assert_eq!(
        diagram
            .resources
            .iter()
            .find(|r| r.name == "web[0]")
            .unwrap()
            .action,
        Action::Replace
    );
    assert!(
        diagram
            .resources
            .iter()
            .all(|r| !r.address.ends_with("aws_instance.web")),
        "there is no phantom unindexed instance"
    );
}
#[test]
fn plan_reading_discards_every_attribute_variable_and_output() {
    let secret = "fixture-only-sensitive-marker";
    let plan=json!({"format_version":"1.99","variables":{"password":{"value":secret}},"outputs":{"token":{"value":secret}},"resource_changes":[{"address":"aws_vpc.main","change":{"actions":["update"],"before":{"secret":secret},"after":{"secret":secret},"after_sensitive":{"secret":true}}}]}).to_string();
    let graph = Diagram::build("Infra", SIMPLE, Some(&plan)).unwrap();
    assert!(!serde_json::to_string(&graph).unwrap().contains(secret));
    assert_eq!(
        graph
            .resources
            .iter()
            .find(|r| r.address == "aws_vpc.main")
            .unwrap()
            .action,
        Action::Update
    );
    assert!(
        Diagram::build("", SIMPLE, Some(&plan.replace("1.99", "2.0")))
            .unwrap_err()
            .contains("major version")
    );
}
#[test]
fn valid_no_change_plans_expand_planned_values_and_destroy_only_plans_work() {
    let unchanged=json!({"format_version":"1.0","planned_values":{"root_module":{"resources":[{"address":"aws_vpc.main[0]","values":{"password":"discard me"}}]}}}).to_string();
    let d = Diagram::build("", r#"digraph {"aws_vpc.main";}"#, Some(&unchanged)).unwrap();
    assert_eq!(d.resources.len(), 1);
    assert_eq!(d.resources[0].address, "aws_vpc.main[0]");
    let removed=json!({"format_version":"1.0","resource_changes":[{"address":"aws_vpc.old","change":{"actions":["delete"]}}]}).to_string();
    let d = Diagram::build("", "digraph {}", Some(&removed)).unwrap();
    assert_eq!(d.resources[0].action, Action::Destroy);
    assert!(!d.resources[0].in_graph);
    assert!(Diagram::build("", "digraph {}", None).is_err());
}
#[test]
fn action_kinds_are_not_conflated_and_unknown_actions_stay_unknown() {
    let names = [
        ("replace_a", json!(["create", "delete"]), Action::Replace),
        ("replace_b", json!(["delete", "create"]), Action::Replace),
        ("new", json!(["create"]), Action::Create),
        ("read", json!(["read"]), Action::Read),
        ("removed", json!(["forget"]), Action::Forget),
        ("future", json!(["future-action"]), Action::Unknown),
    ];
    let changes:Vec<_>=names.iter().map(|(name,actions,_)|json!({"address":format!("aws_vpc.{name}"),"change":{"actions":actions}})).collect();
    let d = Diagram::build(
        "",
        "digraph {}",
        Some(&json!({"format_version":"1.0","resource_changes":changes}).to_string()),
    )
    .unwrap();
    for (name, _, action) in names {
        assert_eq!(
            d.resources.iter().find(|r| r.name == name).unwrap().action,
            action
        );
    }
}
#[test]
fn bounds_are_enforced_before_layout_and_duplicate_changes_are_rejected() {
    let source = format!(
        "digraph{{ {} }}",
        (0..=MAX_RESOURCES)
            .map(|i| format!("\"aws_vpc.v{i}\";"))
            .collect::<String>()
    );
    assert!(Diagram::build("", &source, None)
        .unwrap_err()
        .contains("200"));
    let plan=json!({"format_version":"1.0","resource_changes":[{"address":"aws_vpc.a","change":{"actions":["no-op"]}},{"address":"aws_vpc.a","change":{"actions":["create"]}}]}).to_string();
    assert!(Diagram::build("", SIMPLE, Some(&plan))
        .unwrap_err()
        .contains("duplicate"));
}
#[test]
fn compound_layout_keeps_nodes_inside_modules_and_handles_cycles() {
    for source in [
        include_str!("../examples/graph.dot"),
        r#"digraph { "module.a.aws_vpc.x" -> "module.b.aws_vpc.y" -> "module.a.aws_vpc.x"; "module.a.aws_vpc.x" -> "module.a.aws_vpc.x"; }"#,
    ] {
        let d = Diagram::build("", source, None).unwrap();
        let drawing = layout::place(&d);
        assert!(drawing.placed.width.is_finite() && drawing.placed.height.is_finite());
        for (resource, rect) in d.resources.iter().zip(&drawing.placed.nodes) {
            let index = drawing
                .modules
                .iter()
                .position(|m| m == &resource.module)
                .unwrap();
            assert!(drawing.placed.clusters[index].contains(rect, 0.01));
        }
        for (i, a) in drawing.placed.nodes.iter().enumerate() {
            for b in drawing.placed.nodes.iter().skip(i + 1) {
                assert!(!a.overlaps(b, 0.01));
            }
        }
    }
}

#[test]
fn unknown_escapes_keep_utf8_boundaries_without_panicking() {
    let source = "digraph {\"aws_vpc.main\" [label=\"escaped \\é and \\🌍\"]; }";
    assert!(dot::parse(source).is_ok());
    let invalid = "digraph {\"aws_vpc.\\é\";}";
    assert!(dot::parse(invalid).is_err());
}
