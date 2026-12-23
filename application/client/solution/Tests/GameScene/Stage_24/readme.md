# Stage_24 — Entity extensions

Read-only expression extensions on entities: custom keys, authority, query
ops, per-entity state, and persistence.

## Tests

| Folder | Scope |
|--------|-------|
| `EntityExtensions/*` | ActionEffectAdd, EffectAdd (action/effect-side extension writes); AngleBam family (read, decimals, live updates, write); Authority; DuplicateKey / MissingKey (rejection); ExtensionIndependence; PerEntityState; PrecisionCasting; QueryOps; ReadOnlyView; ReopenReadsStore |
