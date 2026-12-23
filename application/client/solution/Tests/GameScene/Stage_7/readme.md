# Stage_7 — Container views and entity lists

Container-to-panel binding: entity lists, grid views, alignment, overflow, and container mutation.

## Tests

| Folder | Scope |
|--------|-------|
| `ContainerListView` | entityList panel renders one child panel per container entity |
| `ContainerViewAlignment` | Container grid alignment (top-left vs center) on sector grid |
| `DynamicEntityList` | entityList panel dynamically reflects entities added via effects |
| `EntityListBackgroundAnim` | Animated backgrounds on entity list items |
| `EntityListLayout` | Entity list layout arrangement |
| `MutableAddEntity` | getMutableContainersBy + addEntity adds entity to container |
| `Overflow/BarSize` | Scrollbar/overflow bar sizing |
| `Overflow/NativeBarLeak` | Native scrollbar does not leak into layout |
| `Overflow/OverflowViewport` | Overflow viewport clipping and scrolling |
| `Overflow/PanelOverflowFfiTests` | Panel overflow via FFI |
| `Overflow/ScrollBarAnim` | Scrollbar animation |
