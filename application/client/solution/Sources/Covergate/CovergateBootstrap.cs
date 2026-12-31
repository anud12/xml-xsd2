#if GODOT
// Covergate bootstrap (C# coverage layer).
//
// GdUnit4 runs [RequireGodotRuntime] tests inside a spawned Godot process
// (`godot --path . -d -s res://gdunit4_testadapter_v5/GdUnit4TestRunnerScene.cs`),
// so Coverlet's in-testhost collector sees nothing, project autoloads are not
// instantiated under `-s`, and the Godot exit path does not fire .NET's
// AppDomain.ProcessExit — meaning the coverlet tracker inside the instrumented
// assembly never flushes its hits file.
//
// GdUnit4TestRunnerScene (the -s main script) calls Attach() from its _Ready;
// when COVERGATE_CSHARP_OUT is set (the covergate runner sets it; plain
// `dotnet test` runs never do), this periodically — and on exit — invokes the
// injected tracker's `UnloadModule(null, EventArgs.Empty)` inside every loaded
// assembly that carries one (namespace "Coverlet.Core.Instrumentation.Tracker",
// type name "<AssemblyName>_<identifier>"), which writes/merges the hits file
// in %TEMP%. UnloadModule is merge-safe, so repeated flushes are fine.
//
// Pure reflection: no compile-time dependency on coverlet, no-op when the
// env var is unset. See plans/covergate.md.
using Godot;

namespace NewGameProject.Covergate;

using System.Threading;
using System.Threading.Tasks;

public static class CovergateBootstrap {
    public const string EnvOut = "COVERGATE_CSHARP_OUT";
    private const string TrackerNamespace = "Coverlet.Core.Instrumentation.Tracker";
    private const double FlushIntervalSec = 1.0;

    /// <summary>Env-gated entry point, called by GdUnit4TestRunnerScene._Initialize.</summary>
    public static void Attach() {
        string outDir = System.Environment.GetEnvironmentVariable(EnvOut) ?? "";
        if (outDir.Length == 0 || Interlocked.Exchange(ref s_attached, 1) == 1) return; // plain dotnet test / editor runs

        GD.Print($"covergate: bootstrap active, flushing to {outDir}");
        TryWriteMarker(outDir, "ready");
        ProbeReflection(outDir);
        FlushHits(outDir);
        // Godot's shutdown semantics are opaque (no ProcessExit, no guaranteed
        // tree teardown), so keep flushing on a background loop; UnloadModule
        // is merge-safe, so repeated flushes only ever add hits.
        _ = Task.Run(async () => {
            while (true) {
                await Task.Delay(TimeSpan.FromSeconds(FlushIntervalSec));
                FlushHits(outDir);
            }
        });
    }

    private static int s_attached;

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
        } catch (Exception e) {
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
                    } catch (Exception e) {
                        sb.AppendLine($"  {name}: EXCEPTION {e.GetType().Name}: {e.Message}");
                    }
                }
            }
            File.WriteAllText(Path.Combine(outDir, "reflection-probe.txt"), sb.ToString());
        } catch (Exception e) {
            GD.PrintErr("covergate: reflection probe failed: " + e);
        }
    }

    private static void TryWriteMarker(string outDir, string what, string detail = null) {
        try {
            Directory.CreateDirectory(outDir);
            File.WriteAllText(Path.Combine(outDir, $"bootstrap-{what}-{System.Environment.ProcessId}.txt"),
                $"{DateTime.UtcNow:O} pid={System.Environment.ProcessId}" + (detail is null ? "" : "\n" + detail));
        } catch (Exception e) {
            GD.PrintErr("covergate: marker write failed: " + e);
        }
    }
}
#endif