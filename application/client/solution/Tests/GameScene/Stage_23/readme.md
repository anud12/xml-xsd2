# Stage_23 — Window camera

Camera-equipped windows: declaration round-trips, transform layer, and pan
interaction.

## Tests

| Folder | Scope |
|--------|-------|
| `WindowCamera` | Camera declaration combinations and limit-zero round-trip; transform layer does not change 1:1 layout; title drag, screen anchoring, and resize still work; grab pan follows pointer; middle-button pan over inner panel; steer pan constant rate / dead zone / stops on release; edge pan at window edge (top band below title, inert when pointer not near edge, respects player pref) |
