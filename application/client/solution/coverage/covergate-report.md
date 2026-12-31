# Covergate report

- **Generated:** 2026-12-31T17:15:45.330Z
- **Filter:** `FullyQualifiedName~Stage_`
- **Tests:** 370/373 passed, 3 failed
- **Artifacts:** `coverage/covergate/2026-12-31T17-13-19`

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
| csharp | 72.6% | 8076 | 11126 | Sources/** (client product code inside the test assembly) |
| rust | 75.2% | 7594 | 10097 | application/runtime/src/** (the dll exercised by the test run; cargo deps excluded) |
| js | 97.1% | 2998 | 3086 | module JS executed by QuickJS inside the runtime (istanbul statement lines) |


### csharp — top files

| file | line % | covered/total |
|---|---|---|
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\ErrorMessageViewer\ErrorMessageViewer.cs | 100.0% | 66/66 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\HoverOutline.cs | 100.0% | 58/58 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\UiWindow.Pinning.cs | 100.0% | 44/44 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiTraceability.cs | 98.7% | 294/298 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\UiWindow.Positioning.cs | 94.4% | 272/288 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.HoveredInput.cs | 92.9% | 26/28 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.Hover.cs | 92.6% | 126/136 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\IControlDuplicateState.cs | 92.3% | 24/26 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiInputEvent.cs | 90.1% | 236/262 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\Runtime\Types\Sector.cs | 88.2% | 30/34 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiState.cs | 88.0% | 88/100 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiTexturePainter.cs | 87.2% | 232/266 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\Runtime\SectorInterop.cs | 86.9% | 146/168 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\RootNode\RootNode.Flatten.cs | 86.3% | 138/160 |
| E:\workspace\xml-xsd2\application\client\solution\Sources\UI\UiWindow\UiWindow.Interactivity.cs | 86.2% | 862/1000 |

### rust — top files

| file | line % | covered/total |
|---|---|---|
| .\application\runtime\src\ffi_mod\debug\debug_simulate_action\files_map.rs | 100.0% | 22/22 |
| .\application\runtime\src\ffi_mod\misc\clear_state.rs | 100.0% | 3/3 |
| .\application\runtime\src\ffi_mod\misc\free_string.rs | 100.0% | 6/6 |
| .\application\runtime\src\ffi_mod\misc\set_lxm_seed.rs | 100.0% | 3/3 |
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

### js — top files

| file | line % | covered/total |
|---|---|---|
| Tests/GameScene/Stage_0/ConditionReadOnlyExpression/ValueCarryThrough/module/index.js | 100.0% | 17/17 |
| Tests/GameScene/Stage_0/Expression/ListReadOnlyExpression/Count/module/index.js | 100.0% | 20/20 |
| Tests/GameScene/Stage_0/Expression/ListReadOnlyExpression/RandomElement/module/index.js | 100.0% | 15/15 |
| Tests/GameScene/Stage_0/Expression/NumberReadOnlyExpression/Random/module/index.js | 100.0% | 14/14 |
| Tests/GameScene/Stage_0/Expression/NumberReadOnlyExpression/ToStringExpression/module/index.js | 100.0% | 14/14 |
| Tests/GameScene/Stage_10/Sector/SectorGridDiagonalLink/module/index.js | 100.0% | 12/12 |
| Tests/GameScene/Stage_10/Sector/SectorGridDynamic/module/index.js | 100.0% | 11/11 |
| Tests/GameScene/Stage_10/Sector/SectorGridLinkOpening/module/index.js | 100.0% | 12/12 |
| Tests/GameScene/Stage_10/Sector/SectorGridOneWayLink/module/index.js | 100.0% | 11/11 |
| Tests/GameScene/Stage_13/EntityBlueprint/module/index.js | 100.0% | 48/48 |
| Tests/GameScene/Stage_13/NumberBlueprint/module/index.js | 100.0% | 32/32 |
| Tests/GameScene/Stage_13/StringBlueprint/module/index.js | 100.0% | 45/45 |
| Tests/GameScene/Stage_14/EntityFilter/AndOrNot/module/index.js | 100.0% | 17/17 |
| Tests/GameScene/Stage_14/EntityFilter/ByIdMatch/module/index.js | 100.0% | 23/23 |
| Tests/GameScene/Stage_14/EntityFilter/EmptyArrays/module/index.js | 100.0% | 11/11 |

## Notes

- C#: coverlet 6.0.4 offline instrumentation of the test assembly (the GdUnit4
  Godot-subprocess case); scope = Sources/** product code inside the assembly.
- Rust: `-C instrument-coverage` build of libxml_xsd2.dll; profraw written by
  the Godot process via LLVM_PROFILE_FILE; cargo dependencies excluded from scope.
- JS: istanbul-lib-instrument offline pass + env-gated runtime swap/dump
  (src/js_executor/covergate.rs); the vendored QuickJS has no built-in coverage.
- See plans/covergate.md for the full mechanism, gaps and strict-gate path.
