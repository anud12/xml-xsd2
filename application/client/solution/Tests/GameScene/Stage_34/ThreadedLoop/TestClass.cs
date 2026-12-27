using System.Diagnostics;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_34.ThreadedLoop;

/// <summary>
/// Stage_34 — threaded-loop effect application.
///
/// DISCOVERED ISSUE: emitAction from the main thread while the game's 33ms
/// runtime-loop thread runs (Scenes/GameScene/Game.cs — a background thread
/// calling RuntimeInterop.RunIteration every 33ms) can SWALLOW emitted
/// effects: the session observed the toggle action matching the entity while
/// `selected` never landed — identical timings flaked. The emit path is
/// two-staged (the action's emit step parks a plan; RunIteration's
/// process_active_plans queues the effect by name; process_pending_effects
/// fires it) — a step landing on the wrong thread mid-tick lost it.
///
/// ROOT CAUSE (the r34 hunt): rquickjs was built WITHOUT the "parallel"
/// feature, so `update_stack_top()` was a no-op and QuickJS's stack-limit
/// sentinel (stack_top - 1 MiB) stayed pinned to the runtime-CREATING
/// thread (the Godot main thread, where the harness installs the module).
/// Every eval on a thread whose stack sits more than 1 MiB below it threw
/// "Maximum call stack size exceeded" — the loop thread's dispatch/walk/
/// fire evals died mid-tick and the plan's effect was never applied. FIXED
/// by the rquickjs "parallel" feature (application/runtime/Cargo.toml): the
/// inner lock becomes a real Mutex and every `Context::with` refreshes the
/// sentinel to the calling thread. The cargo-level pin
/// (behavior_scripts.rs `threaded_dispatch_from_a_non_loop_thread_lands_the_effect`)
/// forces the adverse stack layout deterministically and fails pre-fix.
///
/// HARNESS WORKAROUND: the GdUnit harness drives RunIteration
/// SINGLE-THREADED (LoadTestScene sets Game.RUN_RUNTIME_LOOP = false; the
/// tests call RuntimeInterop.RunIteration from the test thread), which is
/// deterministic — this stage re-creates the threaded shape on purpose: a
/// worker thread drives RunIteration like the game's loop while the test
/// thread emits the action between iterations.
///
/// ASSERTED (intended behaviour): the emitted effect applies deterministically
/// — `selected` flips 0 -> 1 — and further iterations are no-ops (the effect
/// fires once).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    static string Num(string id, string key) => RuntimeInterop.GetEntityNumberMapValue(id, key);

    [TestCategory("Stage_34")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_emitAction_from_a_non_loop_thread_it_should_apply_the_effect_deterministically() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            // The field's font rides the ARCHIVE (the engine's font cache is
            // static and keyed by path — a font absent from the module's own
            // archive renders context-dependently; see Stage_33).
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // Baseline: nothing selected.
        Assertions.AssertThat(Num("unit-1", "selected")).IsEqual("0");

        // The worker thread drives RunIteration exactly like the game's 33ms
        // runtime-loop thread (Scenes/GameScene/Game.cs); the test thread
        // emits the action from BETWEEN those iterations — the exact shape of
        // the session race.
        var stop = false;
        var loop = new Thread(() => {
            var stopwatch = new Stopwatch();
            while (!Volatile.Read(ref stop)) {
                stopwatch.Restart();
                RuntimeInterop.RunIteration(1);
                stopwatch.Stop();
                var sleep = 33 - stopwatch.ElapsedMilliseconds;
                if (sleep > 0) Thread.Sleep((int)sleep);
            }
        }) { IsBackground = true, Name = "Stage34RuntimeLoop" };
        loop.Start();

        // The emit from the non-loop thread.
        RuntimeInterop.emitAction("toggle-select");

        // The intended behaviour: the emitted effect applies deterministically
        // — `selected` flips. Poll at the loop's cadence (the effect fires on
        // one of the loop thread's iterations; the queue drain follows the
        // plan walk in the same RunIteration).
        var landed = false;
        for (var i = 0; i < 100 && !landed; i++) {
            await Task.Delay(33);
            landed = Num("unit-1", "selected") == "1";
        }

        Volatile.Write(ref stop, true);
        loop.Join(2000);

        // The harness workaround's flush: one more single-threaded iteration.
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);

        // The DECISIVE visual moment (the Stage_29 comparison flow): the
        // rendered selection state — the field window bound to the LIVE
        // `selected` key shows "1" once the threaded emit landed. Pre-fix
        // (the swallowed effect) the same crop shows "0" and mismatches
        // the reference. Captured BEFORE the numeric pin so the viewport
        // gate fails pre-fix too.
        scene.AssertPanelThat("state-panel")
            .ViewportMatches("expected/landed/state-panel.png");

        Assertions.AssertThat(Num("unit-1", "selected"))
            .OverrideFailureMessage("the emitted effect was swallowed: 'selected' never landed after the threaded emit")
            .IsEqual("1");

        // The effect fires once: further iterations are no-ops.
        RuntimeInterop.RunIteration(5);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Num("unit-1", "selected")).IsEqual("1");
    }
}