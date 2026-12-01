use crate::{
    connections::{self, Emphasis},
    icons::{self, Glyph},
    layout::{self, Drawing},
    model::{Action, Diagram, Resource},
};
use pitwall_extension::prelude::*;
use pitwall_extension::tools::{Call, Presented, Reply, ToolError};
use pitwall_extension::{files, tools};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Deserialize)]
pub struct Input {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub dot: String,
    #[serde(default)]
    pub graph_path: String,
    #[serde(default)]
    pub plan_path: String,
}

fn resource_reference(resource: &Resource) -> AnyElement {
    v_flex()
        .gap_1()
        .min_w(px(0.))
        .child(
            text(format!("{} · {}", resource.name, resource.kind))
                .font_mono()
                .text_xs()
                .text_color(Token::Text2),
        )
        .child(
            copyable(&resource.address)
                .mono()
                .tooltip(&resource.address),
        )
        .into_element()
}
#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    scope: String,
    diagram: Diagram,
}
struct View {
    active: Option<String>,
    viewport: Viewport,
    selected: Option<usize>,
    query: String,
    changes: bool,
    importer: bool,
    graph_path: String,
    plan_path: String,
    error: Option<String>,
    size: (f32, f32),
    scope: String,
}
impl Default for View {
    fn default() -> Self {
        let mut viewport = Viewport::default();
        viewport.min_scale = 0.005;
        Self {
            active: None,
            viewport,
            selected: None,
            query: String::new(),
            changes: false,
            importer: false,
            graph_path: String::new(),
            plan_path: String::new(),
            error: None,
            size: (900., 600.),
            scope: String::new(),
        }
    }
}
#[derive(Default)]
pub struct Terraform {
    items: Presented<Stored>,
    drawings: BTreeMap<String, Drawing>,
    views: BTreeMap<String, View>,
}
const MAX_ITEMS: usize = 8;
fn scope(view: &str) -> String {
    files::project(view).map(|p| p.folder).unwrap_or_default()
}
fn read_file(view: &str, path: &str) -> Result<String, String> {
    if path.is_empty()
        || path.len() > 512
        || path.starts_with(['/', '\\'])
        || path.split(['/', '\\']).any(|p| p == "..")
        || path.contains(':')
    {
        return Err("Use a project-relative file path, without .. or an absolute path".into());
    }
    files::read_text(&files::Root::project(view), path).map_err(|_| "Cannot read the project file. Check the path and allow Read project files on this extension’s card.".into())
}
fn load(view: &str, input: &Input) -> Result<Diagram, String> {
    let has_dot = !input.dot.trim().is_empty();
    let has_path = !input.graph_path.trim().is_empty();
    if has_dot == has_path {
        return Err("Provide either DOT text or a graph file path".into());
    }
    let dot = if has_dot {
        input.dot.clone()
    } else {
        read_file(view, input.graph_path.trim())?
    };
    let plan = if input.plan_path.trim().is_empty() {
        None
    } else {
        Some(read_file(view, input.plan_path.trim())?)
    };
    Diagram::build(&input.title, &dot, plan.as_deref())
}
fn action_color(action: Action) -> Token {
    match action {
        Action::Create => Token::Good,
        Action::Update | Action::Replace | Action::Import => Token::Warn,
        Action::Destroy | Action::Forget => Token::Bad,
        _ => Token::Text3,
    }
}
impl Terraform {
    fn view(&mut self, id: &str) -> &mut View {
        self.views.entry(id.into()).or_default()
    }
    fn save(&self) {
        let items: BTreeMap<_, _> = self
            .items
            .iter()
            .filter(|(_, v)| !v.scope.is_empty())
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let _ = storage::set_json("diagrams", &items);
    }
    fn activate(&mut self, view: &str, key: String) {
        let current_scope = self
            .items
            .get(&key)
            .map(|s| s.scope.clone())
            .unwrap_or_default();
        let state = self.view(view);
        state.scope = current_scope;
        state.active = Some(key);
        state.selected = None;
        state.query.clear();
        state.changes = false;
        state.error = None;
        state.importer = false;
        self.fit(view);
    }
    fn fallback(&mut self, view: &str) {
        if self.view(view).active.is_some() {
            return;
        }
        let project = self.view(view).scope.clone();
        if project.is_empty() {
            return;
        }
        let next = self
            .items
            .iter()
            .find(|(_, s)| s.scope == project)
            .map(|(k, _)| k.to_string());
        if let Some(key) = next {
            self.activate(view, key);
        }
    }
    fn ensure(&mut self, key: &str) {
        if !self.drawings.contains_key(key) {
            if let Some(item) = self.items.get(key) {
                self.drawings
                    .insert(key.into(), layout::place(&item.diagram));
            }
        }
    }
    fn fit(&mut self, view: &str) {
        let Some(key) = self.view(view).active.clone() else {
            return;
        };
        self.ensure(&key);
        let Some(drawing) = self.drawings.get(&key) else {
            return;
        };
        let (w, h) = (drawing.placed.width as f32, drawing.placed.height as f32);
        let project = self.view(view).scope.clone();
        let choices = self
            .items
            .iter()
            .filter(|(_, s)| s.scope == project)
            .count();
        let state = self.view(view);
        let panel = if state.selected.is_some() && state.size.0 >= 760. {
            260.
        } else {
            0.
        };
        let importer = if state.importer { 220. } else { 0. };
        let details = if state.selected.is_some() && state.size.0 < 760. {
            180.
        } else {
            0.
        };
        state.viewport.fit(
            0.,
            0.,
            w,
            h,
            (state.size.0 - panel).max(120.),
            (state.size.1 - 116. - importer - details - if choices > 1 { 36. } else { 0. })
                .max(100.),
            20.,
        );
    }
    fn zoom(&mut self, view: &str, factor: f32) {
        let state = self.view(view);
        state
            .viewport
            .zoom_at(factor, state.size.0 / 2., (state.size.1 - 116.) / 2.);
    }
    fn user_import(&mut self, view: &str) {
        let state = self.view(view);
        let input = Input {
            graph_path: state.graph_path.clone(),
            plan_path: state.plan_path.clone(),
            ..Input::default()
        };
        match load(view, &input) {
            Ok(diagram) => {
                let current = self.view(view).active.clone();
                let key = current.unwrap_or_else(|| format!("user:{}", scope(view)));
                if self.items.get(&key).is_none() && self.items.len() >= MAX_ITEMS {
                    self.view(view).error =
                        Some("Eight diagrams are open. Clear one before importing another.".into());
                    return;
                }
                let drawing = layout::place(&diagram);
                let stored = Stored {
                    scope: scope(view),
                    diagram,
                };
                if let Some(origin) = self.items.edit_by_user(&key, stored) {
                    tools::user_edited(origin);
                }
                self.drawings.insert(key.clone(), drawing);
                self.activate(view, key);
                self.save();
            }
            Err(error) => self.view(view).error = Some(error),
        }
    }
    fn clear(&mut self, view: &str) {
        if let Some(key) = self.view(view).active.take() {
            if let Some(origin) = self.items.origin(&key) {
                tools::user_edited(origin);
            }
            self.items.remove(&key);
            self.drawings.remove(&key);
            for state in self.views.values_mut() {
                if state.active.as_ref() == Some(&key) {
                    state.active = None;
                    state.selected = None;
                }
            }
            let views: Vec<_> = self.views.keys().cloned().collect();
            for view in views {
                self.fallback(&view);
            }
            self.save();
        }
    }
}
#[pitwall_extension::tools]
impl Terraform {
    #[tool(kind = "present")]
    fn show(&mut self, call: Call<Input>, cx: &mut Cx<Self>) -> Result<Reply, ToolError> {
        if call.is_append() {
            return Err(ToolError::plain(
                "Show a whole Terraform graph; appending graph fragments is not supported",
            ));
        }
        let mut input = call.input().clone();
        if let Some(size) = call.large_size() {
            if size > 512 * 1024 {
                return Err(ToolError::plain("Graph exceeds the 512 KiB import limit"));
            }
            if !input.dot.is_empty() || !input.graph_path.is_empty() {
                return Err(ToolError::plain(
                    "Use one graph source: from_file, DOT text or graph_path",
                ));
            }
            input.dot = call.large_input().unwrap()?;
        }
        let diagram = load(call.view(), &input).map_err(ToolError::plain)?;
        if self.items.get(&call.key()).is_none() && self.items.len() >= MAX_ITEMS {
            return Err(ToolError::plain(
                "Eight diagrams are open. Clear one before showing another.",
            ));
        }
        let count = diagram.resources.len();
        let view = call.view().to_string();
        let key = call.key();
        let drawing = layout::place(&diagram);
        self.items.present(
            &call,
            Stored {
                scope: call
                    .caller()
                    .project
                    .clone()
                    .unwrap_or_else(|| scope(&view)),
                diagram,
            },
        );
        self.drawings.insert(key.clone(), drawing);
        self.activate(&view, key);
        self.save();
        cx.notify();
        Ok(Reply::text(format!(
            "Showing {count} Terraform resources. Arrows point to dependencies."
        )))
    }
}
impl Tile for Terraform {
    fn new(_cx: &mut Cx<Self>) -> Self {
        let mut this = Self::default();
        if let Ok(Some(items)) = storage::get_json::<BTreeMap<String, Stored>>("diagrams") {
            for (key, item) in items.into_iter().take(MAX_ITEMS) {
                let d = &item.diagram;
                if !item.scope.is_empty()
                    && d.resources.len() <= crate::model::MAX_RESOURCES
                    && d.edges.len() <= crate::model::MAX_EDGES
                    && d.resources
                        .iter()
                        .all(|r| crate::model::Address::parse(&r.address).is_some())
                    && d.edges
                        .iter()
                        .all(|&(a, b)| a < d.resources.len() && b < d.resources.len())
                {
                    this.items.edit_by_user(&key, item);
                }
            }
        }
        this
    }
    fn on_view_opened(&mut self, view: &ViewInfo, _cx: &mut Cx<Self>) {
        let project = scope(&view.id);
        let last = self
            .items
            .iter()
            .filter(|(_, s)| !project.is_empty() && s.scope == project)
            .map(|(k, _)| k.to_string())
            .last();
        self.view(&view.id).scope = project;
        if let Some(key) = last {
            self.activate(&view.id, key);
        }
    }
    fn on_view_closed(&mut self, view: &str, _cx: &mut Cx<Self>) {
        self.views.remove(view);
    }
    fn on_content(&mut self, view: &ViewInfo, cx: &mut Cx<Self>) {
        let Some(content) = &view.content else { return };
        let result = content
            .parse::<Input>()
            .map_err(|_| "This content is not a Terraform diagram request".to_string())
            .and_then(|input| load(&view.id, &input));
        match result {
            Ok(diagram) => {
                let agent = content
                    .caller()
                    .map(|c| c.agent_id.as_str())
                    .unwrap_or("user");
                let key = format!("open:{agent}/{}", content.id().unwrap_or(&view.id));
                if self.items.get(&key).is_none() && self.items.len() >= MAX_ITEMS {
                    self.view(&view.id).error =
                        Some("Eight diagrams are open. Clear one first.".into());
                    if let Some(call) = content.call() {
                        tools::reply(
                            call,
                            Err(ToolError::plain(
                                "Eight diagrams are open. Clear one first.",
                            )),
                        );
                    }
                    cx.notify();
                    return;
                }
                let drawing = layout::place(&diagram);
                let stored = Stored {
                    scope: content
                        .caller()
                        .and_then(|c| c.project.clone())
                        .unwrap_or_else(|| scope(&view.id)),
                    diagram,
                };
                if let Some(origin) = content.call() {
                    self.items.set(origin, &key, stored);
                } else {
                    self.items.edit_by_user(&key, stored);
                }
                self.drawings.insert(key.clone(), drawing);
                self.activate(&view.id, key);
                self.save();
                if let Some(call) = content.call() {
                    tools::reply(call, Ok(Reply::text("Terraform diagram shown")));
                }
            }
            Err(error) => {
                self.view(&view.id).error = Some(error.clone());
                if let Some(call) = content.call() {
                    tools::reply(call, Err(ToolError::plain(error)));
                }
            }
        }
        cx.notify();
    }
    fn on_event(&mut self, event: &Event, cx: &mut Cx<Self>) {
        match event {
            Event::Resize {
                view,
                width,
                height,
            } => {
                self.view(view).size = (*width, *height);
                self.fit(view);
                cx.notify();
            }
            Event::ProjectChanged(view) => {
                let state = self.view(view);
                state.active = None;
                state.selected = None;
                state.graph_path.clear();
                state.plan_path.clear();
                state.error = None;
                state.scope = scope(view);
                self.fallback(view);
                cx.notify();
            }
            Event::UndoPresent(origin) if self.items.undo(*origin) => {
                self.drawings.clear();
                let views: Vec<_> = self.views.keys().cloned().collect();
                for view in views {
                    self.view(&view).selected = None;
                    if self
                        .views
                        .get(&view)
                        .and_then(|s| s.active.as_ref())
                        .is_some_and(|k| self.items.get(k).is_none())
                    {
                        self.view(&view).active = None;
                    }
                    self.fallback(&view);
                    self.fit(&view);
                }
                self.save();
                cx.notify();
            }
            _ => {}
        }
    }
    fn render(&mut self, view: &str, cx: &mut Cx<Self>) -> impl IntoElement {
        let project = self.view(view).scope.clone();
        let active = self.view(view).active.clone();
        let item = active.as_ref().and_then(|k| self.items.get(k)).cloned();
        let title = item
            .as_ref()
            .map(|s| s.diagram.title.as_str())
            .unwrap_or("Terraform Diagrams");
        let id = view.to_string();
        let import = id.clone();
        let fit = id.clone();
        let plus = id.clone();
        let minus = id.clone();
        let clear = id.clone();
        let state = self.view(view);
        let (importer, error, graph_path, plan_path, query, changes, size) = (
            state.importer,
            state.error.clone(),
            state.graph_path.clone(),
            state.plan_path.clone(),
            state.query.clone(),
            state.changes,
            state.size,
        );
        let mut root = v_flex().size_full().min_w(px(0.)).bg(Token::Surface).child(
            h_flex()
                .h(px(40.))
                .px_2()
                .gap_1()
                .items_center()
                .border_b_1()
                .border_color(Token::Line)
                .child(
                    text(title)
                        .font_semibold()
                        .truncate()
                        .min_w(px(0.))
                        .flex_1(),
                )
                .child(
                    button("Import")
                        .small()
                        .on_click(cx.listener(move |this, _, cx| {
                            let v = this.view(&import);
                            v.importer = !v.importer;
                            this.fit(&import);
                            cx.notify();
                        })),
                )
                .child(
                    button("−")
                        .small()
                        .disabled(item.is_none())
                        .tooltip("Zoom out")
                        .on_click(cx.listener(move |this, _, cx| {
                            this.zoom(&minus, 0.8);
                            cx.notify();
                        })),
                )
                .child(
                    button("+")
                        .small()
                        .disabled(item.is_none())
                        .tooltip("Zoom in")
                        .on_click(cx.listener(move |this, _, cx| {
                            this.zoom(&plus, 1.25);
                            cx.notify();
                        })),
                )
                .child(
                    button("Fit")
                        .small()
                        .disabled(item.is_none())
                        .on_click(cx.listener(move |this, _, cx| {
                            this.fit(&fit);
                            cx.notify();
                        })),
                )
                .child(
                    button("Clear")
                        .small()
                        .disabled(item.is_none())
                        .on_click(cx.listener(move |this, _, cx| {
                            this.clear(&clear);
                            cx.notify();
                        })),
                ),
        );
        if importer {
            let graph = id.clone();
            let plan = id.clone();
            let go = id.clone();
            root=root.child(v_flex().p_3().gap_2().border_b_1().border_color(Token::Line)
                .child(text("Import project files").font_semibold())
                .child(input("graph-path").placeholder("Graph path, e.g. infra/graph.dot").value(graph_path).on_change(cx.listener(move|this,v:&str,_|this.view(&graph).graph_path=v.into())))
                .child(input("plan-path").placeholder("Optional plan path, e.g. infra/plan.json").value(plan_path).on_change(cx.listener(move|this,v:&str,_|this.view(&plan).plan_path=v.into())))
                .child(button("Import files").primary().on_click(cx.listener(move|this,_,cx|{this.user_import(&go);cx.notify();})))
                .child(text("Export graph.dot with terraform graph. Add plan.json from terraform show -json for change colors.").text_xs().text_color(Token::Text3)));
        }
        if let Some(error) = error {
            let dismiss = id.clone();
            root = root.child(banner(Tone::Bad, error).on_dismiss(cx.listener(
                move |this, _, cx| {
                    this.view(&dismiss).error = None;
                    cx.notify();
                },
            )));
        }
        let Some(item) = item else {
            let example = id.clone();
            return root.child(empty_state("Terraform, drawn beside your work").id("empty").text("Import Terraform graph output, or ask an agent to show it here. Resources are grouped by module; arrows point to dependencies.").action("Load example",cx.listener(move|this,_,cx|{
                let diagram=Diagram::build("Example infrastructure",include_str!("../examples/graph.dot"),Some(include_str!("../examples/plan.json"))).unwrap();
                let key=format!("user:{}",scope(&example));this.items.edit_by_user(&key,Stored{scope:scope(&example),diagram});this.drawings.remove(&key);this.activate(&example,key);this.save();cx.notify();
            }))).into_element();
        };
        let key = active.unwrap();
        let graph = &item.diagram;
        for (key, factor) in [("+", 1.25), ("=", 1.25), ("-", 0.8)] {
            let view = id.clone();
            let listener = cx.listener(move |this: &mut Self, _: &KeyPress, cx| {
                this.zoom(&view, factor);
                cx.notify();
            });
            cx.bind_key(key, listener);
        }
        for key in ["f", "0"] {
            let view = id.clone();
            let listener = cx.listener(move |this: &mut Self, _: &KeyPress, cx| {
                this.fit(&view);
                cx.notify();
            });
            cx.bind_key(key, listener);
        }
        let choices: Vec<_> = self
            .items
            .iter()
            .filter(|(_, s)| s.scope == project)
            .map(|(k, s)| choice(k, &s.diagram.title))
            .collect();
        if choices.len() > 1 {
            let switch = id.clone();
            let selected = key.clone();
            root = root.child(
                select("diagrams", choices)
                    .selected(selected)
                    .w_full()
                    .on_select(cx.listener(move |this, key: &str, cx| {
                        this.activate(&switch, key.into());
                        cx.notify();
                    })),
            );
        }
        let filter = id.clone();
        let toggle = id.clone();
        root = root.child(
            h_flex()
                .h(px(40.))
                .px_2()
                .gap_2()
                .items_center()
                .border_b_1()
                .border_color(Token::Line)
                .child(
                    search_field("find")
                        .placeholder("Find a resource")
                        .value(query.clone())
                        .flex_1()
                        .min_w(px(0.))
                        .on_change(cx.listener(move |this, v: &str, cx| {
                            this.view(&filter).query = v.into();
                            cx.notify();
                        })),
                )
                .child(
                    checkbox("Changes")
                        .checked(changes)
                        .disabled(!graph.plan)
                        .tooltip("Highlight planned changes")
                        .on_change(cx.listener(move |this, v: &bool, cx| {
                            this.view(&toggle).changes = *v;
                            cx.notify();
                        })),
                ),
        );
        let drawing = self.drawings[&key].clone();
        let state = self.view(view);
        let (viewport, selected) = (state.viewport, state.selected);
        let mut canvas = canvas()
            .id("diagram")
            .size_full()
            .label("Terraform resources and dependencies")
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .transform(viewport);
        for (module, rect) in drawing.modules.iter().zip(&drawing.placed.clusters) {
            canvas = canvas
                .draw(
                    Shape::rect(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
                        .fill(Token::Surface)
                        .stroke(Token::LineStrong, 1.)
                        .radius(10.)
                        .dash([5., 4.]),
                )
                .draws(icons::draw(
                    if module == "root" {
                        Glyph::Root
                    } else {
                        Glyph::Module
                    },
                    rect.x as f32 + 12.,
                    rect.y as f32 + 4.,
                    18.,
                    Token::Text3,
                ))
                .draw(
                    Label::new(
                        if module == "root" {
                            "Root module"
                        } else {
                            module
                        },
                        rect.x as f32 + 38.,
                        rect.y as f32 + 6.,
                    )
                    .size(12.)
                    .semibold()
                    .color(Token::Text3)
                    .max_width((rect.w as f32 - 50.).max(10.)),
                );
        }
        let mut edges: Vec<_> = drawing.placed.edges.iter().zip(&graph.edges).collect();
        // Highlighted incident links sit above unrelated crossings, while all
        // geometry and resource-to-dependency endpoints stay unchanged.
        edges.sort_by_key(|(_, relationship)| {
            matches!(
                Emphasis::for_edge(**relationship, selected),
                Emphasis::DependsOn | Emphasis::RequiredBy
            )
        });
        for (edge, &relationship) in edges {
            let points: Vec<_> = edge
                .points
                .iter()
                .map(|p| (p.x as f32, p.y as f32))
                .collect();
            if let Some(route) = connections::route(&points) {
                canvas = canvas.draws(connections::draw(
                    &route,
                    Emphasis::for_edge(relationship, selected),
                ));
            }
        }
        for (i, (resource, rect)) in graph
            .resources
            .iter()
            .zip(&drawing.placed.nodes)
            .enumerate()
        {
            let matched = query.trim().is_empty()
                || resource
                    .address
                    .to_lowercase()
                    .contains(&query.to_lowercase());
            let muted = !matched || (changes && resource.action == Action::Unchanged);
            let outline = if selected == Some(i) || (!query.trim().is_empty() && matched) {
                Token::Focus
            } else if muted {
                Token::Line
            } else {
                action_color(resource.action)
            };
            let (x, y, w, h) = (rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32);
            let glyph = Glyph::resource(&resource.kind);
            let pick = id.clone();
            canvas = canvas
                .draw(
                    Shape::rect(x, y, w, h)
                        .fill(Token::Surface2)
                        .stroke(outline, if selected == Some(i) { 2.5 } else { 1.5 })
                        .radius(8.),
                )
                .draws(icons::draw(
                    glyph,
                    x + 12.,
                    y + 10.,
                    20.,
                    if muted { Token::Text4 } else { Token::Text2 },
                ))
                .draw(
                    Label::new(&resource.name, x + 42., y + 12.)
                        .size(14.)
                        .semibold()
                        .color(if muted { Token::Text4 } else { Token::Text })
                        .max_width(w - 54.),
                )
                .draw(
                    Label::new(&resource.kind, x + 12., y + 34.)
                        .size(11.)
                        .mono()
                        .color(if muted { Token::Text4 } else { Token::Text2 })
                        .max_width(w - 24.),
                )
                .draw(
                    Label::new(
                        if graph.plan {
                            resource.action.label()
                        } else {
                            "Resource"
                        },
                        x + 12.,
                        y + 58.,
                    )
                    .size(11.)
                    .color(if muted {
                        Token::Text4
                    } else {
                        action_color(resource.action)
                    })
                    .max_width(w - 24.),
                )
                .region(
                    Region::new(format!("resource-{i}"), x, y, w, h, &resource.address)
                        .tooltip(format!(
                            "{} · {} · {}",
                            resource.address,
                            glyph.label(),
                            resource.action.label()
                        ))
                        .on_click(cx.listener(move |this, _, cx| {
                            this.view(&pick).selected = Some(i);
                            cx.notify();
                        })),
                );
        }
        let pan = id.clone();
        let wheel = id.clone();
        canvas = canvas
            .on_pointer(cx.listener(move |this, p: &Pointer, cx| {
                if this.view(&pan).viewport.on_pointer(p) {
                    cx.notify();
                }
            }))
            .on_wheel(cx.listener(move |this, p: &Pointer, cx| {
                if this.view(&wheel).viewport.on_pointer(p) {
                    cx.notify();
                }
            }));
        let mut body = if size.0 >= 760. {
            h_flex().id("body").flex_1().min_h(px(0.)).child(canvas)
        } else {
            v_flex().id("body").flex_1().min_h(px(0.)).child(canvas)
        };
        if let Some(resource) = selected.and_then(|i| graph.resources.get(i)) {
            let close = id.clone();
            let index = selected.unwrap();
            let mut details = v_flex()
                .id("details")
                .p_3()
                .gap_2()
                .overflow_y_scroll()
                .bg(Token::Surface2)
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(text("Resource details").font_semibold())
                        .child(button("Close").small().on_click(cx.listener(
                            move |this, _, cx| {
                                this.view(&close).selected = None;
                                cx.notify();
                            },
                        ))),
                )
                .child(text(&resource.name).font_mono().font_semibold())
                .child(
                    copyable(&resource.address)
                        .mono()
                        .tooltip(&resource.address),
                )
                .child(text("Type").text_xs().text_color(Token::Text3))
                .child(copyable(&resource.kind).mono())
                .child(text("Module").text_xs().text_color(Token::Text3))
                .child(copyable(&resource.module).mono())
                .child(text("Plan").text_xs().text_color(Token::Text3))
                .child(
                    text(if graph.plan {
                        resource.action.label()
                    } else {
                        "No plan loaded"
                    })
                    .text_color(action_color(resource.action)),
                )
                .child(
                    text("Solid highlight: depends on")
                        .text_xs()
                        .text_color(Token::Text3),
                )
                .child(
                    text("Dashed highlight: required by")
                        .text_xs()
                        .text_color(Token::Text3),
                )
                .child(text("Depends on").font_semibold().text_sm());
            let deps: Vec<_> = graph
                .edges
                .iter()
                .filter(|&&(a, _)| a == index)
                .map(|&(_, b)| &graph.resources[b])
                .collect();
            if deps.is_empty() {
                details = details.child(
                    text("No dependency links in this graph")
                        .text_sm()
                        .text_color(Token::Text3),
                );
            }
            for dep in deps {
                details = details.child(resource_reference(dep));
            }
            details = details.child(text("Required by").font_semibold().text_sm());
            let dependents: Vec<_> = graph
                .edges
                .iter()
                .filter(|&&(_, target)| target == index)
                .map(|&(source, _)| &graph.resources[source])
                .collect();
            if dependents.is_empty() {
                details = details.child(
                    text("None in this graph")
                        .text_sm()
                        .text_color(Token::Text3),
                );
            }
            for dependent in dependents {
                details = details.child(resource_reference(dependent));
            }
            if !resource.in_graph {
                details=details.child(text("Plan-only resource: historical dependency links are not present in the current graph.").text_sm().text_color(Token::Text3));
            }
            details = details.child(
                text("Resource attribute values are not loaded into this view.")
                    .text_xs()
                    .text_color(Token::Text3),
            );
            if size.0 >= 760. {
                details = details
                    .w(px(260.))
                    .h_full()
                    .border_l_1()
                    .border_color(Token::Line);
            } else {
                details = details
                    .h(px(180.))
                    .w_full()
                    .border_t_1()
                    .border_color(Token::Line);
            }
            body = body.child(details);
        }
        let summary = format!(
            "{} resources · {} links · Arrows point to dependencies{}",
            graph.resources.len(),
            graph.edges.len(),
            if graph.plan { " · Plan overlay" } else { "" }
        );
        root.child(body).child(h_flex().h(px(28.)).px_2().items_center().border_t_1().border_color(Token::Line).child(text(summary).text_xs().text_color(Token::Text3).truncate().tooltip("Terraform resource-level dependency links. Plan instances expand these links; they are not network traffic paths."))).into_element()
    }
}
