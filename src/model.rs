//! The only plan information retained is identity and action, never values.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RESOURCES: usize = 200;
pub const MAX_EDGES: usize = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub module: String,
    pub kind: String,
    pub name: String,
    pub static_address: String,
}
impl Address {
    pub fn parse(address: &str) -> Option<Self> {
        if address.is_empty() || address.len() > 512 || address.chars().any(char::is_control) {
            return None;
        }
        let mut parts = Vec::new();
        let mut start = 0;
        let b = address.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'[' {
                let at = i;
                i += 1;
                let mut quote = false;
                let mut escape = false;
                while i < b.len() {
                    if escape {
                        escape = false;
                        i += 1;
                        continue;
                    }
                    if b[i] == b'\\' && quote {
                        escape = true;
                        i += 1;
                        continue;
                    }
                    if b[i] == b'"' {
                        quote = !quote;
                    }
                    if b[i] == b']' && !quote {
                        break;
                    }
                    i += 1;
                }
                if i == b.len() {
                    return None;
                }
                let key: Value = serde_json::from_str(&address[at + 1..i]).ok()?;
                if !(key.is_string() || key.as_u64().is_some()) {
                    return None;
                }
                i += 1;
                if i < b.len() && b[i] != b'.' {
                    return None;
                }
            } else if b[i] == b'.' {
                parts.push(address[start..i].to_string());
                start = i + 1;
                i += 1;
            } else {
                i += 1;
            }
        }
        parts.push(address[start..].into());
        let mut plain = Vec::new();
        for part in &parts {
            let id = part.split('[').next()?;
            let mut chars = id.chars();
            let first = chars.next()?;
            if !(first.is_alphabetic() || first == '_')
                || !chars.all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            {
                return None;
            }
            plain.push(id);
        }
        let mut resource = 0;
        while plain.get(resource) == Some(&"module") {
            parts.get(resource + 1)?;
            resource += 2;
            if resource > 32 {
                return None;
            }
        }
        let is_data = plain.get(resource) == Some(&"data");
        let offset = resource + usize::from(is_data);
        if parts.len() != offset + 2 {
            return None;
        }
        let module = if resource == 0 {
            "root".into()
        } else {
            parts[..resource].join(".")
        };
        let kind = if is_data {
            format!("data.{}", plain[offset])
        } else {
            plain[offset].to_string()
        };
        Some(Self {
            module,
            kind,
            name: parts[offset + 1].clone(),
            static_address: plain.join("."),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Action {
    #[default]
    Unchanged,
    Create,
    Update,
    Replace,
    Destroy,
    Read,
    Import,
    Forget,
    Unknown,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unchanged => "Unchanged",
            Self::Create => "Create",
            Self::Update => "Update",
            Self::Replace => "Replace",
            Self::Destroy => "Destroy",
            Self::Read => "Read",
            Self::Import => "Import",
            Self::Forget => "Forget",
            Self::Unknown => "Other change",
        }
    }
    fn parse(actions: &[Value], importing: bool) -> Self {
        let actions = actions
            .iter()
            .map(Value::as_str)
            .collect::<Option<Vec<_>>>();
        match actions.as_deref() {
            Some(["create", "delete"] | ["delete", "create"]) => Self::Replace,
            Some(["no-op"]) if importing => Self::Import,
            Some(["no-op"]) => Self::Unchanged,
            Some(["create"]) => Self::Create,
            Some(["update"]) => Self::Update,
            Some(["delete"]) => Self::Destroy,
            Some(["read"]) => Self::Read,
            Some(["forget"]) => Self::Forget,
            _ => Self::Unknown,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resource {
    pub address: String,
    pub module: String,
    pub kind: String,
    pub name: String,
    pub action: Action,
    pub in_graph: bool,
}
impl Resource {
    fn new(address: &str, action: Action) -> Result<Self, String> {
        let parsed = Address::parse(address)
            .ok_or("The graph or plan contains an invalid resource address")?;
        Ok(Self {
            address: address.into(),
            module: parsed.module,
            kind: parsed.kind,
            name: parsed.name,
            action,
            in_graph: true,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagram {
    pub title: String,
    pub resources: Vec<Resource>,
    pub edges: Vec<(usize, usize)>,
    pub plan: bool,
}
impl Diagram {
    pub fn build(title: &str, dot: &str, plan: Option<&str>) -> Result<Self, String> {
        let title = title.trim();
        if title.len() > 160 || title.chars().any(char::is_control) {
            return Err("Diagram title must be plain text, at most 160 bytes".into());
        }
        let parsed = crate::dot::parse(dot).map_err(|e| e.to_string())?;
        let plan_resources = match plan {
            Some(json) => read_plan(json)?,
            None => BTreeMap::new(),
        };
        let mut resources = BTreeMap::new();
        let mut mapping: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for address in parsed.nodes {
            let static_address = Address::parse(&address).unwrap().static_address;
            let matches: Vec<_> = plan_resources
                .iter()
                .filter(|(candidate, _)| {
                    if address.contains('[') {
                        *candidate == &address
                    } else {
                        Address::parse(candidate)
                            .is_some_and(|a| a.static_address == static_address)
                    }
                })
                .map(|(a, action)| (a.clone(), *action))
                .collect();
            if matches.is_empty() {
                resources.insert(address.clone(), Resource::new(&address, Action::Unchanged)?);
                mapping.insert(address.clone(), vec![address]);
            } else {
                mapping.insert(address, matches.iter().map(|(a, _)| a.clone()).collect());
                for (address, action) in matches {
                    resources.insert(address.clone(), Resource::new(&address, action)?);
                }
            }
        }
        // Removed configuration resources remain visible as disconnected nodes.
        // Their historical dependencies cannot be reconstructed from today's DOT.
        for (address, action) in plan_resources {
            if let std::collections::btree_map::Entry::Vacant(entry) = resources.entry(address) {
                let mut resource = Resource::new(entry.key(), action)?;
                resource.in_graph = false;
                entry.insert(resource);
            }
        }
        if resources.is_empty() {
            return Err("This graph and plan contain no Terraform resources".into());
        }
        if resources.len() > MAX_RESOURCES {
            return Err("Plan expansion exceeds 200 resources; import a smaller graph".into());
        }
        let resources: Vec<_> = resources.into_values().collect();
        let indexes: BTreeMap<_, _> = resources
            .iter()
            .enumerate()
            .map(|(i, r)| (r.address.as_str(), i))
            .collect();
        let mut edges = BTreeSet::new();
        for (from, to) in parsed.edges {
            for a in &mapping[&from] {
                for b in &mapping[&to] {
                    edges.insert((indexes[a.as_str()], indexes[b.as_str()]));
                    if edges.len() > MAX_EDGES {
                        return Err("Plan expansion exceeds 600 dependency links".into());
                    }
                }
            }
        }
        Ok(Self {
            title: if title.is_empty() {
                "Terraform resources".into()
            } else {
                title.into()
            },
            resources,
            edges: edges.into_iter().collect(),
            plan: plan.is_some(),
        })
    }
}

fn read_plan(source: &str) -> Result<BTreeMap<String, Action>, String> {
    if source.len() > 4 * 1024 * 1024 {
        return Err("Plan exceeds the 4 MiB import limit".into());
    }
    let value: Value = serde_json::from_str(source).map_err(|e| {
        format!(
            "Invalid plan JSON at line {}, column {}",
            e.line(),
            e.column()
        )
    })?;
    let version = value
        .get("format_version")
        .and_then(Value::as_str)
        .ok_or("Missing plan format_version; export with `terraform show -json` first")?;
    if version.split('.').next() != Some("1") {
        return Err(
            "Unsupported Terraform JSON major version; this extension reads format 1.x".into(),
        );
    }
    let empty = Vec::new();
    let changes = match value.get("resource_changes") {
        Some(changes) => changes
            .as_array()
            .ok_or("Plan resource_changes must be an array")?,
        None if value.get("planned_values").is_some_and(Value::is_object) => &empty,
        None => {
            return Err(
                "This is not a saved plan JSON document: resource_changes is missing".into(),
            )
        }
    };
    if changes.len() > MAX_RESOURCES {
        return Err("Plan exceeds 200 resource changes".into());
    }
    let mut resources = BTreeMap::new();
    fn planned(
        module: &Value,
        depth: usize,
        out: &mut BTreeMap<String, Action>,
    ) -> Result<(), String> {
        if depth > 32 {
            return Err("Plan modules are nested too deeply".into());
        }
        if let Some(resources) = module.get("resources") {
            for resource in resources
                .as_array()
                .ok_or("Plan resources must be an array")?
            {
                let address = resource
                    .get("address")
                    .and_then(Value::as_str)
                    .ok_or("Planned resource is missing its address")?;
                if Address::parse(address).is_none() {
                    return Err("Planned resource has an invalid address".into());
                }
                out.insert(address.to_string(), Action::Unchanged);
                if out.len() > MAX_RESOURCES {
                    return Err("Plan exceeds 200 resources".into());
                }
            }
        }
        if let Some(children) = module.get("child_modules") {
            for child in children
                .as_array()
                .ok_or("Plan child_modules must be an array")?
            {
                planned(child, depth + 1, out)?;
            }
        }
        Ok(())
    }
    if let Some(root) = value.pointer("/planned_values/root_module") {
        planned(root, 0, &mut resources)?;
    }
    let mut changed = BTreeSet::new();
    for resource in changes {
        let address = resource
            .get("address")
            .and_then(Value::as_str)
            .ok_or("Plan resource change is missing its address")?;
        if Address::parse(address).is_none() {
            return Err("Plan contains an invalid resource address".into());
        }
        let change = resource
            .get("change")
            .ok_or("Plan resource is missing its change record")?;
        let actions = change
            .get("actions")
            .and_then(Value::as_array)
            .ok_or("Plan resource is missing its action list")?;
        resources.insert(
            address.into(),
            Action::parse(actions, change.get("importing").is_some()),
        );
        if !changed.insert(address) {
            return Err("Plan contains duplicate resource change addresses".into());
        }
    }
    if resources.len() > MAX_RESOURCES {
        return Err("Plan exceeds 200 resources".into());
    }
    Ok(resources)
}
