# Stage_14 — Entity filter system

Structured entity filtering: predicates, composition, edge cases.

## Tests

| Folder | Scope |
|--------|-------|
| `AndOrNot` | Boolean composition (AND, OR, NOT) of filter predicates |
| `ByIdMatch` | Exact and substring id matching (no first-entity fallback) |
| `EmptyArrays` | Empty filter arrays (no-op, no crash) |
| `FiltersLeaf` | Single-leaf filter predicate evaluation |
| `Malformed` | Malformed filter structures (graceful rejection) |
| `Members` | Filter by container membership |
| `NoMatch` | Filters that match no entities (empty result, no fallback) |
| `ParentsInKey` | Parent chain matching in filter keys |
