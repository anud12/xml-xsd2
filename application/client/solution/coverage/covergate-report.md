# Covergate report

- **Generated:** 2026-12-31T15:40:50.576Z
- **Filter:** `FullyQualifiedName~Stage_25`
- **Tests:** 9/9 passed, 0 failed
- **Artifacts:** `coverage/covergate/2026-12-31T15-40-12`

## Tool versions

- dotnet: 9.0.203
- cargo: cargo 1.90.0 (840b83a10 2025-07-30)
- node: v24.14.0
- llvm-cov: 20.1.8-rust-1.90.0-stable
- coverlet: 6.0.4 (coverlet.collector / coverlet.core)
- istanbul-lib-instrument: 6.0.3
- gdunit4: 5.1.0-rc3 (adapter 3.0.0)

## Layer totals

| layer | line coverage | covered | total | scope |
|---|---|---|---|---|
| csharp | 28.5% | 3074 | 10784 | Sources/** (client product code inside the test assembly) |
| rust | 55.6% | 5601 | 10078 | application/runtime/src/** (the dll exercised by the test run; cargo deps excluded) |
| js | 98.1% | 404 | 412 | module JS executed by QuickJS inside the runtime (istanbul statement lines) |


### csharp — top files

| file | line % | covered/total |
|---|---|---|
| E:\workspace\xml-xsd2\application\client\solution\Sources\Covergate\CovergateBootstrap.cs | 89.5% | 136/152 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.Reparent.cs | 80.0% | 40/50 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\Runtime\EntityInterop.cs | 78.9% | 30/38 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\InsetBox.cs | 75.0% | 30/40 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiState.cs | 74.0% | 74/100 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.Flatten.cs | 68.8% | 110/160 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\UiWindow.cs | 65.2% | 146/224 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiSlab.cs | 57.2% | 356/622 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.cs | 54.7% | 398/728 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\UiWindow.Positioning.cs | 50.7% | 146/288 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.LayeredClick.cs | 49.4% | 76/154 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.Hover.cs | 47.1% | 64/136 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiInputEvent.cs | 46.6% | 122/262 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\Runtime\RuntimeInterop.cs | 38.3% | 220/574 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\UiWindow.Background.cs | 36.8% | 228/620 |

### rust — top files

| file | line % | covered/total |
|---|---|---|
| .\application\runtime\src\ffi_mod\debug\debug_simulate_action\files_map.rs | 100.0% | 22/22 |
| .\application\runtime\src\ffi_mod\misc\clear_state.rs | 100.0% | 3/3 |
| .\application\runtime\src\ffi_mod\misc\free_string.rs | 100.0% | 6/6 |
| .\application\runtime\src\js_executor\context_builders.rs | 100.0% | 19/19 |
| .\application\runtime\src\js_executor\extract_invoke.rs | 100.0% | 156/156 |
| .\application\runtime\src\js_executor\js_strings_effect.rs | 100.0% | 12/12 |
| .\application\runtime\src\js_executor\pending_ctx_p2.rs | 100.0% | 1/1 |
| .\application\runtime\src\js_executor\pending_ctx_p3.rs | 100.0% | 1/1 |
| .\application\runtime\src\js_executor\scheduled_ctx_p2.rs | 100.0% | 1/1 |
| .\application\runtime\src\js_executor\scheduled_ctx_p3.rs | 100.0% | 1/1 |
| .\application\runtime\src\js_executor\scheduled_effects.rs | 100.0% | 34/34 |
| .\application\runtime\src\js_host_api\mod.rs | 100.0% | 60/60 |
| .\application\runtime\src\js_host_api\script_behavior.rs | 100.0% | 123/123 |
| .\application\runtime\src\js_host_api\script_blueprint.rs | 100.0% | 24/24 |
| .\application\runtime\src\js_host_api\script_emit.rs | 100.0% | 56/56 |

### js — top files

| file | line % | covered/total |
|---|---|---|
| Tests/GameScene/Stage_25/PathfindingMove/SelectThenClickToMove/module/index.js | 98.6% | 68/69 |
| Tests/GameScene/Stage_25/PathfindingMove/StopOrder/module/index.js | 98.1% | 53/54 |
| Tests/GameScene/Stage_25/PathfindingMove/EntityMovesOnBoard/module/index.js | 98.1% | 51/52 |
| Tests/GameScene/Stage_25/PathfindingMove/EntityPositionMoved/module/index.js | 98.1% | 51/52 |
| Tests/GameScene/Stage_25/PathfindingMove/MultiUnit/module/index.js | 98.0% | 49/50 |
| Tests/GameScene/Stage_25/PathfindingMove/RetargetMidWalk/module/index.js | 97.9% | 46/47 |
| Tests/GameScene/Stage_25/PathfindingMove/ArrivalEndsLoop/module/index.js | 97.7% | 43/44 |
| Tests/GameScene/Stage_25/PathfindingMove/ReloadPersistence/module/index.js | 97.7% | 43/44 |

## Notes

- C#: coverlet 6.0.4 offline instrumentation of the test assembly (the GdUnit4
  Godot-subprocess case); scope = Sources/** product code inside the assembly.
- Rust: `-C instrument-coverage` build of libxml_xsd2.dll; profraw written by
  the Godot process via LLVM_PROFILE_FILE; cargo dependencies excluded from scope.
- JS: istanbul-lib-instrument offline pass + env-gated runtime swap/dump
  (src/js_executor/covergate.rs); the vendored QuickJS has no built-in coverage.
- See plans/covergate.md for the full mechanism, gaps and strict-gate path.
