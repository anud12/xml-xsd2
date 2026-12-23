# Stage_25 — Pathfinding move command (end-to-end RTS move)

Validates the pathfinding extension (`setGoal`/`clearGoal`/`advance`, A* in the
runtime) wired into the full RTS move loop: UI click → action → recurring
`move-entity` effect → published `worldX`/`worldY` + `moveGoalX`/`moveGoalY`
number fields rendered by `ui.field` viewport windows. Every test asserts the
UI viewport across `RunIteration` steps, not just runtime state.

## Tests

| Folder | Scope |
|--------|-------|
| `PathfindingMove/SetGoalAndWalk` | Click emits the move action; x/y fields advance per `RunIteration` until arrival; goal keys published then removed; mid-walk screenshot assertion |
| `PathfindingMove/DetourAroundBlocked` | Static obstacle column blocks the straight line; the viewport shows the unit routing around it via the open corridor and landing exactly on the goal |
| `PathfindingMove/MultiUnit` | Two units, one command each: both schedule entries stay live (per-payload unit/goal), both move on independent schedules, both arrivals end their loops |
| `PathfindingMove/SelectThenClickToMove` | Full RTS loop on one field window: the selection lives in a UI slot (`ui.setSlot`) — clicking a unit's cell runs `emitSetter`, clicking an empty cell commands the slot-held unit to pathfind there (condition-combinator branching, no hidden global reads); unit-1 is selected and moved first, then unit-2 after arrival. The selected unit's marker swaps to a white-bordered sprite; marker nodes prove the on-screen movement (cell*27 px), and field/probe window captures (0.5-alpha checkerboards of distinct colors) prove the visual state at every step |
| `PathfindingMove/RetargetMidWalk` | A second command mid-walk replaces the goal; the unit re-paths from its CURRENT cell (not the old trajectory); a stale scheduled payload dies on its gate instead of resurrecting the old goal |
| `PathfindingMove/StopOrder` | `clearGoal` order halts movement: goal keys removed, the pending schedule dies on its gate, and the viewport fields freeze |
| `PathfindingMove/ArrivalEndsLoop` | After arrival the recurring schedule is dead: 100 further `RunIteration` steps change nothing in the viewport or the goal keys |
| `PathfindingMove/ReloadPersistence` | Hot reload without state clear keeps position and goal keys; re-issuing the same order resumes movement from the current cell to arrival |
| `PathfindingMove/EntityMovesOnBoard` | The unit rendered as a `trackView` node on a board window physically changes its ON-SCREEN pixel position per tick (deterministic 10 px header + 20 px cells); per-step board captures (start / each change / arrived) prove the visible movement |
| `PathfindingMove/EntityPositionMoved` | The entity's ACTUAL container position moves: asserted through the FFI container position API (`EntityInterop.GetEntityById("unit-1").X/.Y`, position-key aware) at (0,0) → (1,0) → (2,0) → (3,0); the blueprint publishes state.x/y to the real `x`/`y` keys and the trackView reads them directly, so the board captures prove the container movement visually |
