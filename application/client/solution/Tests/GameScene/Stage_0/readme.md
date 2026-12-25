# Stage_0 — Static UI rendering

Baseline panel rendering with no interactivity or data binding.

## Tests

| Folder | Scope |
|--------|-------|
| `Background` | Panel background color/texture rendering |
| `Background/Fit` | Texture fill mode `"fit"` (uniform contain, centered, letterboxed) |
| `Background/NestedLayout` | Nested row/column layout: row → [full-height panel, column → [top, bottom]] |
| `Background/PaintMode` | Texture fill modes (stretch/tile), 9-slice, per-slot paint override |
| `Border` | Panel border (default and custom) rendering |
| `Border/CameraCorner` | Border rendering on bordered camera windows (corner gaps) |
| `Border/Default` | Default border rendering |
| `Border/FrameOpen` | Frame-open border variant |
| `Border/Placement` | Border placement (`inside`/`outside`) |
| `ChildPanels` | Nested child panel layout |
| `ConditionReadOnlyExpression/InputCombinations` | onInput `{and|or|not}` combination recursion gating the input reaction |
| `ConditionReadOnlyExpression/ValueCarryThrough` | Condition expression value propagation through ifTrue/ifFalse |
| `ContentText` | Static text content rendering with font |
| `DivLayout` | Div layout (row/column) child arrangement |
| `EsModule` | ES module entrypoint loading and panel creation |
| `Existence` | Panel existence (show/hide) verification |
| `Expression/ContainerReadOnlyExpression/Entities` | Type-level: `ContainerReadOnlyExpression.entities` must be `ArrayReadOnlyExpression<EntityReadOnlyExpression>` (scoped module lint) |
| `Expression/ListReadOnlyExpression/Count` | `count()` on a list expression: returns element count and updates when the list changes |
| `Expression/ListReadOnlyExpression/ExactlyOne` | `exactlyOne()` on a list expression: present iff exactly one value, absent for zero or multiple |
| `Expression/ListReadOnlyExpression/Map` | Type-level: `map` returns `ListReadOnlyExpression<U>` of the callback's mapped element type (not the original) (scoped module lint) |
| `Expression/ListReadOnlyExpression/RandomElement` | `randomElement()` on a list expression |
| `Expression/NumberReadOnlyExpression/Random` | Random number expression |
| `Expression/NumberReadOnlyExpression/ToStringExpression` | Number-to-string expression conversion |
| `Font` | Font rendering (base) |
| `Font/ColorChange` | Font color rendering |
| `Font/SizeChange` | Font size rendering |
| `OnClick` | Panel click event registration + the UI input API aspects (kind views, conjoined assertions, keys, button identity, empty combination, modifiers, guard branching) |
| `OnClickCursor` | Cursor change on hover/click + cursor cell resolution inside the onInput execute callback |
| `PanelSurface` | Panel surface (title bar, content area) layout |
| `Positioning` | Absolute panel positioning (x, y) |
| `ScreenRegion` | Screen region clipping |
| `Typescript/ModuleImport` | TypeScript module compilation, imports, and execution |
| `ViewportSize` | Viewport dimension reporting |
