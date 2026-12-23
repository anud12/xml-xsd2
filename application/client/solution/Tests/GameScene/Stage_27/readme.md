# Stage_27 — Entity views (filter-sourced item views)

`ui.entityView(name, { filter }, render)` — a filter-sourced view that is not
a node: the returned handle embeds into any window/panel's children, and each
tick the engine evaluates the FilterArg over every entity and splices the
render's items (a required list of node ids, each stamped `options.entity`) in
at the marker. The same handle embedded in two hosts materializes per-site
clones (`@site`-suffixed ids); items disappear when the filter stops matching.

## Tests

| Folder | Scope |
|--------|-------|
| `EntityView/FilterItemsAcrossHosts` | hp > 0 filter over three entities: the two units materialize items in BOTH hosts (base items under `field`, `@1` clones under `minimap`) at their declared (cell*40+5) offsets, the shrub (no hp) never matches; clicking an item window writes the selection slot (probe field reflects it, ringed sprite in both hosts); a bump window toggles unit-1's hp, so its items are removed from both hosts on a filter miss and re-materialize on revival; idle iterations are no-ops — window captures at every step |
