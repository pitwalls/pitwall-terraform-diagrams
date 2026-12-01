# Changelog

## 0.2.0

- Add theme-aware vector glyphs for root/child modules and compute, database,
  storage, network, queue, function, container, identity and configuration types.
- Keep unknown provider/resource types neutral and preserve full Terraform type
  labels, dependency direction, planned actions, resource hit regions and zoom.
- Draw icons using local canvas primitives; no provider logos, image downloads
  or extra permissions are needed.
- Make dependency arrows easier to follow with stronger arrowheads, contrasting
  line separation and rounded existing bends. Select a resource to distinguish
  outgoing dependencies from incoming required-by links, listed in its inspector.
- Clear resource selection when Undo restores a graph so links never highlight
  another resource at the previous numeric position.
