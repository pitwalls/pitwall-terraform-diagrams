//! A static preview of the same sanitized model and layout used by the tile.
use terraform_diagrams::{
    layout,
    model::{Action, Diagram},
};
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn main() {
    let diagram = Diagram::build(
        "Example infrastructure",
        include_str!("graph.dot"),
        Some(include_str!("plan.json")),
    )
    .unwrap();
    let drawing = layout::place(&diagram);
    let p = &drawing.placed;
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" role="img" aria-label="Terraform example resource diagram"><style>text{{font-family:Inter,Arial,sans-serif}}</style><defs><marker id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M0 0L8 4L0 8Z" fill="#8c95a5"/></marker></defs><rect width="100%" height="100%" fill="#0e1117"/>"##,
        p.width + 32.,
        p.height + 76.
    );
    out += r##"<text x="24" y="28" fill="#f1f4f8" font-size="17" font-weight="600">Terraform · Example infrastructure</text><text x="24" y="49" fill="#a3adbd" font-size="12">Resource dependency graph · arrows point to dependencies</text><g transform="translate(16 60)">"##;
    for (module, r) in drawing.modules.iter().zip(&p.clusters) {
        out += &format!(
            r##"<rect x="{}" y="{}" width="{}" height="{}" rx="10" fill="#0e1117" stroke="#465063" stroke-dasharray="5 4"/><text x="{}" y="{}" fill="#a3adbd" font-size="12">{}</text>"##,
            r.x,
            r.y,
            r.w,
            r.h,
            r.x + 12.,
            r.y + 18.,
            escape(module)
        );
    }
    for edge in &p.edges {
        let points = edge
            .points
            .iter()
            .map(|p| format!("{},{}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(" ");
        out += &format!(
            r##"<polyline points="{points}" fill="none" stroke="#8c95a5" stroke-width="1.4" marker-end="url(#arrow)"/>"##
        );
    }
    for (node, r) in diagram.resources.iter().zip(&p.nodes) {
        let color = match node.action {
            Action::Create => "#45c98c",
            Action::Update | Action::Replace | Action::Import => "#f1b64e",
            Action::Destroy | Action::Forget => "#ed7373",
            _ => "#8691a3",
        };
        out += &format!(
            r##"<g><title>{}</title><rect x="{}" y="{}" width="{}" height="{}" rx="8" fill="#181e28" stroke="{}" stroke-width="1.5"/><text x="{}" y="{}" fill="#eef2f7" font-size="14" font-weight="600">{}</text><text x="{}" y="{}" fill="#b6c0cf" font-size="11">{}</text><text x="{}" y="{}" fill="{}" font-size="11">{}</text></g>"##,
            escape(&node.address),
            r.x,
            r.y,
            r.w,
            r.h,
            color,
            r.x + 12.,
            r.y + 25.,
            escape(&node.name),
            r.x + 12.,
            r.y + 46.,
            escape(&node.kind),
            r.x + 12.,
            r.y + 70.,
            color,
            node.action.label()
        );
    }
    out += "</g></svg>";
    println!("{out}");
}
