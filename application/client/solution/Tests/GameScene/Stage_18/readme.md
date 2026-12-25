# Stage_18 — Slot selection and inspection

## Tests

| Folder | Scope |
|--------|-------|
| `Stage_18/SlotSelection` | Godot clicks select an entity through a typed UI setter, change its displayed animation, and pass the entity reference and count to an action. |
| `Stage_18/SlotTypes` | TypeScript checks that slot leaf types carry through reads, setter patches, and emitSetter payloads. |
| `Stage_18/SlotConditionSerialization` | Serialization-only: a CONDITION in a slot renders "true"/"false" through the ifTrue/ifFalse branch protocol in the `ui.field` value-binding path — never "undefined". The live state-leaf proxy path is pinned by the Rust ui test `condition_slot_leaves_serialize_through_the_branch_protocol`. |
| `ErrorMessageViewer` | Runtime/action error messages surface in the viewer: viewer shows the guard denial message; denials stack with appended messages and fade each independently; appended messages drain in order; the effect `apply` message drains after the tick |
