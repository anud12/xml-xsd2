# Stage_26 — Expression-driven panel positions

`panel.x`/`panel.y` accept `NumberReadOnlyExpression`s. Declared geometry is
the fallback; expression axes are re-evaluated every tick against live entity
state. Division (panel) nodes honor the same geometry rules as windows.

## Tests

| Folder | Scope |
|--------|-------|
| `EntityPanelPosition` | Static expression position resolves and sticks; window x/y tracks a bumped hero entity number across ticks; a throwing expression falls back to the declared/default geometry; drag override wins over entity position; a division (panel) tracks the entity number across ticks — each asserted per-node and at the viewport with screenshot captures |
