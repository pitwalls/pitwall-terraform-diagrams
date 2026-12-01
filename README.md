# Terraform Diagrams for Pitwall

A native Terraform resource diagram beside your coding agents. Resources are
arranged inside their Terraform modules. Dependency arrows, zoom, pan and a
clickable resource inspector make a large graph easier to explore. Theme-aware
vector icons distinguish root and child modules, compute, databases, storage,
networking, queues, functions, containers, identity and configuration. Unknown
resource types keep a neutral icon; full Terraform type labels remain visible. An optional
saved plan adds **Create**, **Update**, **Replace**, **Destroy**, **Read**, **Import**
and **Forget** labels using Pitwall's theme colors.

Select a resource to highlight its incident dependencies. Solid highlighted
arrows show what it **depends on**; dashed highlighted arrows show resources it
is **required by**. The inspector lists both directions. Every arrow still points
from the supplied resource to its dependency; these are not network-traffic paths.

Requires Pitwall 0.9.0 or later. Version 0.2.0 uses Pitwall’s preview Tile SDK.
[Source and releases](https://github.com/pitwalls/pitwall-terraform-diagrams).

![Native Terraform diagram with plan change labels](screenshots/diagram-dark.png)

## Open a diagram

Export a resource-only graph from the appropriate initialized Terraform project:

```sh
terraform graph > graph.dot
```

In the extension, choose **Import**, enter `graph.dot` as a project-relative path,
and choose **Import files**. Allow **Read project files** on the extension's card
for file imports. A tool call with inline DOT works without that permission.
**Load example** opens a synthetic infrastructure diagram immediately.

For colors from an existing saved plan, export its JSON locally:

```sh
terraform show -json saved.tfplan > plan.json
```

Add `plan.json` in the optional plan-path field. This is the saved-plan document,
not the streaming output of `terraform plan -json`. The extension itself does not
run Terraform or contact a backend.

Plan exports can contain sensitive plaintext. Keep them in your project, out of
source control and chat transcripts. The importer extracts only resource
addresses, module/type/name and action kinds; resource attributes, variables,
outputs and provider credentials are not rendered, saved or logged.

## Use it with an agent

Ask: “Show this Terraform project's resource diagram on the right.” The agent
can call `terraform-diagrams__show`:

```json
{
  "item": "infrastructure",
  "title": "Application infrastructure",
  "graph_path": "infra/graph.dot",
  "plan_path": "infra/plan.json"
}
```

`dot` can replace `graph_path` with inline default Terraform graph output. The
same agent/item updates the same diagram; separate agents keep separate items.
Invalid input preserves the existing diagram. Undo restores the previous
presentation. Importing over an agent's diagram makes it yours, so that agent
cannot replace your edit. A diagram selector appears when several diagrams are
open in the same project. **Clear** removes the selected saved diagram.

The bundled [agent skill](agents/SKILL.md) explains the tool and input handling.

## Read the graph correctly

- Arrows point **from a resource to its dependency**, not along network traffic.
- Frames represent Terraform **module addresses**, not cloud subnets or VPCs.
- The default Terraform graph is resource-level. Plan `count`/`for_each` instances
  expand those resource-level links; the display does not claim per-instance
  execution dependencies finer than the graph supplied.
- Deleted resources absent from the current configuration remain visible as
  plan-only nodes. Their historical dependency links are unavailable.
- Click a resource to inspect its address, type, module, plan action and outgoing
  dependency links. Attribute values are deliberately not part of the view.
- Search highlights matching addresses. **Changes** highlights non-unchanged
  resources when a plan is loaded. `+`, `−`, **Fit**, wheel/trackpad pan and pinch
  operate on the native canvas. The `+`, `-`, `F` and `0` keys zoom or fit
  while a text field is not focused.
- The reader accepts default `terraform graph` output. Operational graphs from
  `-type`/`-plan`, arbitrary Graphviz programs and HCL source are not inputs.

Imports are bounded to 512 KiB of DOT, 4 MiB of plan JSON, 200 resource instances,
600 links, and eight saved diagrams. Oversized/unsupported inputs fail with a
message rather than silently dropping nodes. Unscoped examples stay in the current session; project-scoped diagrams are saved.
Only Terraform JSON format 1.x is
accepted; unknown action kinds are labeled **Other change**.

## Build, test and package

The SDK and C4 layout library are pinned to public Git commits in `Cargo.toml`.
The pinned Rust toolchain includes `wasm32-wasip2`; `Cargo.lock` freezes the
resolved dependencies. `.pitwall-sdk-rev` names the matching SDK/checker revision.
The build and Cargo wrapper share path-remapping flags, including test harness
child builds, so release components do not embed source/cache/target locations.
The component build audits its bytes before copying the artifact.

```sh
python3 scripts/cargo.py test --locked
python3 scripts/cargo.py clippy --locked --all-targets -- -D warnings
python3 scripts/check-deps.py
python3 scripts/build-component.py
pitwall extension check .
pitwall extension pack .
```

The build script discovers the actual Cargo-reported component artifact and
works with a custom `CARGO_TARGET_DIR`. CI runs the same locked build, native
and guest lint, native/runtime tests, dependency-boundary check and offline
extension check. The manually triggered **Prepare unsigned release candidate**
workflow produces an unsigned package, SHA-256 and source/SDK commits as an
artifact. It does not sign or publish a GitHub release.

For a signed release, download the `.pwtile` and its adjacent `.pwtile.pwsig`
from [Releases](https://github.com/pitwalls/pitwall-terraform-diagrams/releases),
then use Pitwall’s **Install from file**. Review the publisher and requested
permissions before enabling it.

To try the unsigned local preview, install this folder through Pitwall's
**Settings → Extensions → Install from folder** and review its permissions. A
public catalog release needs a publisher-signed package; private signing keys
are not part of this project.

## Native publication screenshots

The screenshots are captured from the actual extension inside Pitwall’s native
GPUI renderer, using a temporary app data folder and the synthetic example.
No production extension is installed or enabled. To regenerate them on macOS:

```sh
python3 scripts/native-screenshots.py --pitwall /path/to/pitwall --out screenshots
```

The script creates and removes a separate Git worktree at `.pitwall-sdk-rev`;
it does not edit the given checkout’s working files. A native pixel regression
rejects a collapsed/blank canvas before writing the pictures. Both dark and
light overview/inspector screenshots are included.

## License and credits

Apache-2.0, see [LICENSE](LICENSE). Uses the public Pitwall Tile SDK and the
Apache-2.0 [C4 tile core](https://github.com/pitwalls/pitwall-c4) for layered,
compound graph layout (Dagre). The UI and Terraform readers live in this project.
Terraform is a HashiCorp product; this extension is an independent visualization
and does not bundle Terraform.
