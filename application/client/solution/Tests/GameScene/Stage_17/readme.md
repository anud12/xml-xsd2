# Stage_17 — Action guard

Guarded actions: denial messages, stacking, and drain semantics.

## Tests

| Folder | Scope |
|--------|-------|
| `ActionGuard` | Guarded action dispatch: false guard denies and drains the composed message; equal-value denial; true/absent guard runs `apply`; join prefix/suffix resolve; guard exception reported as denial; viewer shows the denial message, stacks denials and appended messages (fading each independently), drains them in order, and drains the `apply` message after the tick |
