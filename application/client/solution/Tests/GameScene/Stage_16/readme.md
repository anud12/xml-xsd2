# Stage_16 — Window positioning and drag & drop

Window link positioning against live targets and drag/drop interaction.

## Tests

| Folder | Scope |
|--------|-------|
| `WindowPositioning` | Linked window follows target movement/resize; cursor follows simulated mouse; drag overrides link across layout passes; missing target falls back to parent origin |
| `ContainerDrag` | Drag a container's child window to another container moves the container entity |
| `ContainerDragResize` | Entity still drops onto a resized container window |
| `DragDropBuy` | Land for sale dropped on inventory is bought: moves to inventory, cost deducted (effect carries the entity id through the action-args bridge) |
| `DragDropChannels` | Independent drag channels are isolated |
| `DragDropVisual` | Ghost and drop feedback render and the drop completes |
