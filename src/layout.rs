use crate::model::Diagram;
use c4_tile::layout::{
    Dagre, End, Layout, LayoutCluster, LayoutEdge, LayoutGraph, LayoutNode, Placed,
};
use c4_tile::mermaid::flowchart::Direction;
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Drawing {
    pub placed: Placed,
    pub modules: Vec<String>,
}
pub fn place(diagram: &Diagram) -> Drawing {
    let mut modules = vec!["root".to_string()];
    for r in &diagram.resources {
        let parsed = crate::model::Address::parse(&r.address).unwrap();
        if parsed.module == "root" {
            continue;
        }
        // Module names can include quoted index keys containing dots.
        let mut end = 0;
        let mut quote = false;
        let mut escape = false;
        let mut bracket = 0;
        for (i, c) in parsed.module.char_indices() {
            if escape {
                escape = false;
                continue;
            }
            if c == '\\' && quote {
                escape = true;
                continue;
            }
            if c == '"' {
                quote = !quote;
            }
            if !quote {
                if c == '[' {
                    bracket += 1;
                }
                if c == ']' {
                    bracket -= 1;
                }
                if c == '.' && bracket == 0 {
                    end += 1;
                    if end % 2 == 0 {
                        modules.push(parsed.module[..i].into());
                    }
                }
            }
        }
        modules.push(parsed.module);
    }
    modules.sort_by_key(|m| (m.len(), m.clone()));
    modules.dedup();
    let ids: BTreeMap<_, _> = modules
        .iter()
        .enumerate()
        .map(|(i, m)| (m.as_str(), i))
        .collect();
    let clusters = modules
        .iter()
        .map(|m| {
            let parent = if m == "root" {
                None
            } else {
                modules
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| *p != m && m.starts_with(&format!("{p}.module.")))
                    .max_by_key(|(_, p)| p.len())
                    .map(|(i, _)| i)
                    .or(Some(ids["root"]))
            };
            LayoutCluster {
                parent,
                title_w: (if m == "root" { 11 } else { m.chars().count() } as f64 * 7.).min(500.)
                    + 26.,
            }
        })
        .collect();
    let graph = LayoutGraph {
        direction: Direction::LeftRight,
        nodes: diagram
            .resources
            .iter()
            .map(|r| LayoutNode {
                w: 230.,
                h: 82.,
                parent: Some(ids[r.module.as_str()]),
            })
            .collect(),
        clusters,
        edges: diagram
            .edges
            .iter()
            .map(|&(a, b)| LayoutEdge {
                from: End::Node(a),
                to: End::Node(b),
                label: None,
            })
            .collect(),
    };
    let placed = Dagre::default().layout(&graph);
    Drawing { placed, modules }
}
