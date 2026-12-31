#if GODOT
// Covergate bootstrap (C# coverage layer + per-test boundary attribution).
//
// GdUnit4 runs [RequireGodotRuntime] tests inside a spawned Godot process
// (`godot --path . -d -s res://gdunit4_testadapter_v5/GdUnit4TestRunnerScene.cs`),
// so Coverlet's in-testhost collector sees nothing, project autoloads are not
// instantiated under `-s`, and the Godot exit path does not fire .NET's
// AppDomain.ProcessExit — meaning the coverlet tracker inside the instrumented
// assembly never flushes its hits file on its own.
//
// GdUnit4TestRunnerScene (the -s main script) calls Attach() from its _Ready;
// when COVERGATE_CSHARP_OUT is set (the covergate runner sets it; plain
// `dotnet test` runs never do), this periodically — and on exit — invokes the
// injected tracker's `UnloadModule(null, EventArgs.Empty)` inside every loaded
// assembly that carries one (namespace "Coverlet.Core.Instrumentation.Tracker",
// type name "<AssemblyName>_<identifier>"), which writes/merges the hits file
// in %TEMP%. UnloadModule is merge-safe, so repeated flushes are fine.
//
// PER-TEST ATTRIBUTION (COVERGATE_PER_TEST_OUT): the runner scene IS the
// SceneTree main loop; GdUnit4's child-side executor (GodotGdUnit4RestServer)
// runs each suite through an ExecutionContext whose `EventListeners` holds the
// single ITestEventListener the pipe server. The bootstrap hooks the main
// loop's `process_frame` signal; on the main thread it reads the execution
// context out of the "ExecutionContext" named TLS slot (set by
// ExecutionContext's ctor on the thread that started the suite command) and
// swaps the listener array's single entry for a BoundaryListener proxy. From
// then every GdUnit4 test event (TestBefore/TestAfter, SuiteBefore/SuiteAfter)
// passes through the proxy, which at each TestAfter writes that test's
// COVERAGE DELTA:
//
//   C#    — hits-<n>.bin: the coverlet hits-array delta (TestAfter minus
//           TestBefore snapshot) in coverlet's binary hits format
//           ([int32 length][int32 hits]*), directly consumable by the
//           covergate-cs `report --hits` command;
//   Rust  — prof-<n>.profraw via the runtime's `covergate_dump_profile`
//           export (LLVM counter snapshot; the runner diffs consecutive
//           snapshots);
//   JS    — js-<n>.json via `covergate_dump_js` (cumulative
//           globalThis.__coverage__ snapshot; the runner diffs consecutive
//           snapshots);
//   plus one boundaries.jsonl line per event (fully-qualified test name etc).
//
// The covergate runner (tools/covergate/run.mjs --per-test) turns those
// deltas into the per-test /coverage folders; see plans/covergate.md.
//
// Pure reflection for coverlet (no compile-time dependency) and for the
// GdUnit4 internals (ExecutionContext is internal); the GdUnit4 PUBLIC api
// types (ITestEventListener/ITestEvent/EventType) are referenced directly.
// Everything is a no-op when the env vars are unset. See plans/covergate.md.
using Godot;

namespace NewGameProject.Covergate;

using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;

public static class CovergateBootstrap {
    public const string EnvOut = "COVERGATE_CSHARP_OUT";
    public const string EnvPerTestOut = "COVERGATE_PER_TEST_OUT";
    private const string TrackerNamespace = "Coverlet.Core.Instrumentation.Tracker";
    private const string CtxSlotName = "ExecutionContext";
    private const double FlushIntervalSec = 1.0;

    /// <summary>Env-gated entry point, called by GdUnit4TestRunnerScene._Initialize.</summary>
    public static void Attach() {
        string outDir = System.Environment.GetEnvironmentVariable(EnvOut) ?? "";
        if (outDir.Length == 0 || Interlocked.Exchange(ref s_attached, 1) == 1) return; // plain dotnet test / editor runs

        GD.Print($"covergate: bootstrap active, flushing to {outDir}");
        TryWriteMarker(outDir, "ready");
        ProbeReflection(outDir);
        FlushHits(outDir);

        // Per-test boundary attribution (opt-in via COVERGATE_PER_TEST_OUT).
        string perTestOut = System.Environment.GetEnvironmentVariable(EnvPerTestOut) ?? "";
        if (perTestOut.Length > 0) {
            s_perTestOut = perTestOut;
            try { Directory.CreateDirectory(perTestOut); } catch { /* reported below */ }
            TryWriteMarker(outDir, $"per-test-{perTestOut}");
        }

        // Godot's shutdown semantics are opaque (no ProcessExit, no guaranteed
        // tree teardown), so keep flushing on a background loop; UnloadModule
        // is merge-safe, so repeated flushes only ever add hits.
        _ = Task.Run(async () => {
            while (true) {
                await Task.Delay(TimeSpan.FromSeconds(FlushIntervalSec));
                FlushHits(outDir);
                if (s_perTestOut.Length > 0) TryHookProcessFrame(outDir);
            }
        });
    }

    private static int s_attached;
    private static string s_perTestOut = "";

    // ------------------------------------------------------------- per-test

    private static int s_frameHooked;
    private static int s_boundaryN;
    private static int[]? s_startHits;
    private static LocalDataStoreSlot? s_ctxSlot;
    private static readonly HashSet<object> s_injected = new(ReferenceEqualityComparer.Instance);
    private static PropertyInfo? s_listenersProp;
    private static bool s_profileExportOk = true;
    private static bool s_jsExportOk = true;

    /// <summary>
    /// Connects the main loop's `process_frame` signal (deferred, so the
    /// connection happens on the main thread) once the runner scene is the
    /// main loop. The frame handler reads the GdUnit4 ExecutionContext out of
    /// the named TLS slot on the MAIN thread — the same thread that started
    /// the suite command (GodotGdUnit4RestServer.Process runs from the runner
    /// node's _Process) — and injects the BoundaryListener proxy.
    /// </summary>
    private static void TryHookProcessFrame(string outDir) {
        if (Interlocked.Exchange(ref s_frameHooked, 1) == 1) return;
        try {
            if (Godot.Engine.GetMainLoop() is not SceneTree tree) {
                Interlocked.Exchange(ref s_frameHooked, 0); // retry next tick
                return;
            }
            tree.CallDeferred(SceneTree.MethodName.Connect, "process_frame", Callable.From(new Action(OnFrame)));
            TryWriteMarker(outDir, "frame-hooked");
        } catch (System.Exception e) {
            Interlocked.Exchange(ref s_frameHooked, 0);
            TryWriteMarker(outDir, $"frame-hook-failed-{e.GetType().Name}");
        }
    }

    /// <summary>Main-thread frame tick: find the running ExecutionContext and wrap its listener.</summary>
    private static void OnFrame() {
        try {
            s_ctxSlot ??= Thread.GetNamedDataSlot(CtxSlotName);
            var ctx = Thread.GetData(s_ctxSlot);
            if (ctx is null) return;
            if (!s_injected.Add(ctx)) return;

            s_listenersProp ??= ctx.GetType().GetProperty("EventListeners",
                BindingFlags.NonPublic | BindingFlags.Instance);
            var listeners = s_listenersProp?.GetValue(ctx);
            string how;
            if (listeners is System.Array arr && arr.Length == 1
                    && arr.GetValue(0) is GdUnit4.Api.ITestEventListener first) {
                arr.SetValue(new BoundaryListener(first), 0);
                how = "array";
            } else if (listeners is System.Collections.IList list && list.Count == 1
                    && list[0] is GdUnit4.Api.ITestEventListener firstList) {
                list[0] = new BoundaryListener(firstList);
                how = "list";
            } else {
                how = $"unexpected:{listeners?.GetType().Name ?? "null"}";
            }
            TryWriteMarker(s_perTestOut, $"injected-{how}-{ctx.GetType().Name}");
        } catch (System.Exception e) {
            TryWriteMarker(s_perTestOut, $"inject-failed-{e.GetType().Name}-{e.Message}");
        }
    }

    /// <summary>Copies the coverlet tracker's live hits array (null when cold).</summary>
    private static int[]? SnapshotHits() {
        try {
            foreach (var assembly in AppDomain.CurrentDomain.GetAssemblies()) {
                if (assembly.GetName().Name != "New Game Project") continue;
                var tracker = FindTracker(assembly);
                if (tracker is null) continue;
                if (tracker.GetField("HitsArray")?.GetValue(null) is int[] hits)
                    return (int[])hits.Clone();
            }
        } catch { /* cold/unloaded */ }
        return null;
    }

    /// <summary>Element-wise delta of two hits arrays (clamped at 0; null-safe).</summary>
    private static int[] DiffHits(int[]? from, int[]? to) {
        int len = Math.Max(from?.Length ?? 0, to?.Length ?? 0);
        var delta = new int[len];
        for (int i = 0; i < len; i++) {
            int d = (to is not null && i < to.Length ? to[i] : 0)
                  - (from is not null && i < from.Length ? from[i] : 0);
            delta[i] = d > 0 ? d : 0;
        }
        return delta;
    }

    // ------------------------------------------------------ global flushing

    public static void FlushHits(string outDir) {
        try {
            int flushed = 0;
            long totalHits = 0;
            var scan = new System.Text.StringBuilder();
            foreach (var assembly in AppDomain.CurrentDomain.GetAssemblies()) {
                Type tracker = FindTracker(assembly);
                if (tracker is null) { if (assembly.GetName().Name == "New Game Project") scan.AppendLine("New Game Project: NO TRACKER FOUND"); continue; }
                // The tracker's static HitsArray is initialised by its cctor on
                // first hit; UnloadModule dereferences it, so skip cold trackers.
                var hitsArray = tracker.GetField("HitsArray");
                if (hitsArray?.GetValue(null) is not int[] hits) {
                    scan.AppendLine($"tracker {tracker.Name}: HitsArray null/cold");
                    continue;
                }
                totalHits += hits.Sum();
                var flushHitFile = tracker.GetField("FlushHitFile");
                bool flushOn = flushHitFile is null || !Equals(flushHitFile.GetValue(null), false);
                scan.AppendLine($"tracker {tracker.Name}: sum={totalHits} flushHitFile={flushOn}");
                if (!flushOn) continue;
                tracker.GetMethod("UnloadModule",
                    new[] { typeof(object), typeof(EventArgs) })
                    ?.Invoke(null, new object[] { null, EventArgs.Empty });
                flushed++;
            }
            if (s_scanDump < 3) {
                s_scanDump++;
                TryWriteMarker(outDir, $"scan{s_scanDump}-flushed{flushed}-sum{totalHits}", scan.ToString());
            }
            if (flushed > 0)
                TryWriteMarker(outDir, $"flushed-{flushed}-sum{totalHits}", null);
        } catch (System.Exception e) {
            GD.PrintErr("covergate: hits flush failed: " + e);
        }
    }

    private static int s_scanDump;

    private static Type FindTracker(System.Reflection.Assembly assembly) {
        try {
            foreach (var type in assembly.GetTypes())
                if (type.Namespace == TrackerNamespace &&
                    type.Name.StartsWith(assembly.GetName().Name + "_"))
                    return type;
        } catch (System.Reflection.ReflectionTypeLoadException) {
            // partially loadable assembly — not ours
        }
        return null;
    }

    /// <summary>Debug: dump how the Godot process sees the test assembly's types/attributes.</summary>
    private static void ProbeReflection(string outDir) {
        try {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine($"pid={System.Environment.ProcessId} at={DateTime.UtcNow:O}");
            var caseAttrType = AppDomain.CurrentDomain.GetAssemblies()
                .Select(a => { try { return a.GetType("GdUnit4.TestCaseAttribute"); } catch { return null; } })
                .FirstOrDefault(t => t != null);
            foreach (var assembly in AppDomain.CurrentDomain.GetAssemblies()) {
                if (assembly.GetName().Name != "New Game Project") continue;
                sb.AppendLine($"assembly: {assembly.FullName} loc={assembly.Location}");
                foreach (var name in new[] {
                    "GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.StopOrder.TestClass",
                    "GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.SetGoalAndWalk.TestClass",
                    "GdUnit4.Examples.Basics.Setup.Test.GdUnitTest",
                }) {
                    try {
                        var t = assembly.GetType(name);
                        if (t is null) { sb.AppendLine($"  GetType({name}) -> null"); continue; }
                        var methods = t.GetMethods();
                        var withCase = caseAttrType is null ? -1 : methods.Count(m =>
                            m.GetCustomAttributesData()
                                .Any(a => a.AttributeType == caseAttrType));
                        sb.AppendLine($"  {name}: methods={methods.Length} testCase={withCase}");
                    } catch (System.Exception e) {
                        sb.AppendLine($"  {name}: EXCEPTION {e.GetType().Name}: {e.Message}");
                    }
                }
            }
            File.WriteAllText(Path.Combine(outDir, "reflection-probe.txt"), sb.ToString());
        } catch (System.Exception e) {
            GD.PrintErr("covergate: reflection probe failed: " + e);
        }
    }

    private static void TryWriteMarker(string outDir, string what, string detail = null) {
        try {
            if (string.IsNullOrEmpty(outDir)) return;
            Directory.CreateDirectory(outDir);
            File.WriteAllText(Path.Combine(outDir, $"bootstrap-{what}-{System.Environment.ProcessId}.txt"),
                $"{DateTime.UtcNow:O} pid={System.Environment.ProcessId}" + (detail is null ? "" : "\n" + detail));
        } catch (System.Exception e) {
            GD.PrintErr("covergate: marker write failed: " + e);
        }
    }

    // ============================================================ boundary

    /// <summary>
    /// ITestEventListener proxy installed into the running suite's
    /// ExecutionContext: forwards every event to the GdUnit4 pipe-server
    /// listener and snapshots the coverage layers at each test boundary.
    /// </summary>
    private sealed class BoundaryListener : GdUnit4.Api.ITestEventListener {
        private readonly GdUnit4.Api.ITestEventListener _inner;
        private readonly System.Diagnostics.Stopwatch _testStopwatch = new();

        public BoundaryListener(GdUnit4.Api.ITestEventListener inner) => _inner = inner;

        // The interface declares these with protected setters (unreachable via
        // an interface qualifier); the engine never reads them back from the
        // command listener, so plain auto-properties suffice.
        public int CompletedTests { get; set; }
        public bool IsFailed { get; set; }

        public void PublishEvent(GdUnit4.Api.ITestEvent testEvent) {
            try {
                OnBoundaryEvent(testEvent);
            } catch (System.Exception e) {
                TryWriteMarker(s_perTestOut, $"boundary-failed-{e.GetType().Name}", e.Message);
            }
            _inner.PublishEvent(testEvent);
        }

        private void OnBoundaryEvent(GdUnit4.Api.ITestEvent e) {
            switch (e.Type) {
                case GdUnit4.Api.EventType.SuiteBefore:
                case GdUnit4.Api.EventType.SuiteAfter:
                    AppendBoundary(e, e.Type == GdUnit4.Api.EventType.SuiteBefore ? "suite-before" : "suite-after", 0);
                    break;

                case GdUnit4.Api.EventType.TestBefore:
                    s_startHits = SnapshotHits();
                    _testStopwatch.Restart();
                    break;

                case GdUnit4.Api.EventType.TestAfter: {
                    int n = ++s_boundaryN;
                    int[] delta = DiffHits(s_startHits, SnapshotHits());
                    s_startHits = null;

                    // C# hits delta in coverlet's binary hits format.
                    string hitsPath = Path.Combine(s_perTestOut, $"hits-{n:D4}.bin");
                    using (var fs = File.Create(hitsPath))
                    using (var bw = new BinaryWriter(fs)) {
                        bw.Write(delta.Length);
                        foreach (int v in delta) bw.Write(v);
                    }

                    // Rust LLVM counter snapshot + cumulative JS snapshot.
                    long elapsedMs = _testStopwatch.ElapsedMilliseconds;
                    TryDumpRust(n);
                    TryDumpJs(n);

                    AppendBoundary(e, "test-after", elapsedMs, delta.Sum());
                    break;
                }
            }
        }

        private void TryDumpRust(int n) {
            if (!s_profileExportOk) return;
            try {
                CovergateRuntime.DumpProfile(Path.Combine(s_perTestOut, $"prof-{n:D4}.profraw"));
            } catch (EntryPointNotFoundException) {
                s_profileExportOk = false; // uninstrumented dll — no export
                TryWriteMarker(s_perTestOut, "rust-export-missing");
            } catch (DllNotFoundException e) {
                s_profileExportOk = false;
                TryWriteMarker(s_perTestOut, $"rust-dll-missing-{e.Message}");
            } catch (System.Exception e) {
                TryWriteMarker(s_perTestOut, $"rust-dump-failed-{e.GetType().Name}", e.Message);
            }
        }

        private void TryDumpJs(int n) {
            if (!s_jsExportOk) return;
            try {
                CovergateRuntime.DumpJs(Path.Combine(s_perTestOut, $"js-{n:D4}.json"));
            } catch (EntryPointNotFoundException) {
                s_jsExportOk = false;
                TryWriteMarker(s_perTestOut, "js-export-missing");
            } catch (DllNotFoundException e) {
                s_jsExportOk = false;
                TryWriteMarker(s_perTestOut, $"js-dll-missing-{e.Message}");
            } catch (System.Exception e) {
                TryWriteMarker(s_perTestOut, $"js-dump-failed-{e.GetType().Name}", e.Message);
            }
        }

        private void AppendBoundary(GdUnit4.Api.ITestEvent e, string kind, long elapsedMs, int hitsDelta = 0) {
            try {
                Directory.CreateDirectory(s_perTestOut);
                string line = System.Text.Json.JsonSerializer.Serialize(new {
                    n = kind == "test-after" ? s_boundaryN : 0,
                    kind,
                    fqn = e.FullyQualifiedName,
                    displayName = e.DisplayName,
                    elapsedMs,
                    hitsDelta,
                    at = DateTime.UtcNow.ToString("O"),
                }) + "\n";
                File.AppendAllText(Path.Combine(s_perTestOut, "boundaries.jsonl"), line);
            } catch { /* best effort */ }
        }
    }

    /// <summary>
    /// P/Invokes into libxml_xsd2 for the per-test dump seams
    /// (src/ffi_mod/misc/covergate_dump.rs). The profile export only exists
    /// in the covergate-instrumented build (--cfg covergate_profile).
    /// </summary>
    private static class CovergateRuntime {
        private const string Lib = "libxml_xsd2";

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void covergate_dump_profile([MarshalAs(UnmanagedType.LPStr)] string path);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void covergate_dump_js([MarshalAs(UnmanagedType.LPStr)] string path);

        public static void DumpProfile(string path) => covergate_dump_profile(path);

        public static void DumpJs(string path) => covergate_dump_js(path);
    }
}
#endif