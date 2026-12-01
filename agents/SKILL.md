---
name: terraform-diagrams
description: Show a Terraform resource dependency diagram beside your terminal in Pitwall, with optional saved-plan change colors.
---

# Terraform Diagrams

Use `terraform-diagrams__show` when the user wants to see Terraform infrastructure
as a diagram. Export the default resource graph from the appropriate initialized
Terraform project, then call the tool with `graph_path` relative to that project,
or send the DOT text with `dot`. Give it a short `title` and a stable `item` so
later calls update that diagram in place. Pitwall supplies `where` and `of` for
placement; for example, show it to the right of your terminal.

For planned changes, add a project-relative `plan_path` naming the JSON export
from `terraform show -json <saved-plan>`. This is different from the streaming
output of `terraform plan -json`. Plan/state exports can contain secrets: keep
exports local, avoid printing them in the conversation, and never put plan JSON
in the `dot` field. The extension extracts resource identities/actions and
ignores attribute values, variables and outputs.

The diagram shows resource dependencies, not network traffic or provider topology.
Arrows point from a resource to what it depends on. Module frames come from
resource addresses. Plan instances expand resource-level links. A deleted
resource missing from the current graph stays visible without historical links.

Only use exported files the user authorized you to create/read. The extension
never runs Terraform itself. A graph-file or plan-file import requires the
extension's Read project files grant; inline DOT does not. Fix a reported input
problem and call the same item again. Invalid imports leave its previous diagram
in place. Do not overwrite a diagram the user edited; use a new item instead.
