# Stage_21 — Track views and layered click pass-through

Track view geometry, headers, cells, scrolling, and click/hover routing between
overlapping views.

> Note: there is no `Stage_22` — the number was skipped historically; stages are feature gates, not a contiguous sequence.

## Tests

| Folder | Scope |
|--------|-------|
| `TrackView` | Track lengths and header lengths resolve geometry; header mutations round-trip |
| `TrackViewPanel` | Track view hosted in a panel: empty cell click reaches the view; click and hover use track cells |
| `TrackViewDropCell` | Live drops distinguish signed keys from no-cell |
| `TrackViewDynamicChildren` | Entity position update preserves item id |
| `TrackViewHeaderOverrides` | Header overrides preserve defaults and insets |
| `TrackViewResizeCursor` | Header cursor reflects resize capability |
| `TrackViewScroll` | Track view scrolls in both axes |
| `LayeredViewBlocker` | Stop-blocking layer between covering and lower view; routing never passes a plain stop blocker |
| `LayeredViewPassthrough` | Passive covering lets clicks/hover route to the lower view and its items respond |
