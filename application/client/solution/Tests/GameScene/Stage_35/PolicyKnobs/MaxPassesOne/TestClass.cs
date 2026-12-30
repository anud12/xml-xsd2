using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_35.PolicyKnobs;

/// <summary>
/// Stage_35 — the maxPasses knob (decision 7) feeds the pipeline.
///
/// The cargo scene `collision_max_passes_knob_feeds_the_pipeline`
/// rebuilt as a module: a crosses b (northbound vs westbound — the
/// GLIDE pair, the slide clears the overlap so a LATER pass can collect
/// the next pair) and d/e meet head-on (the BUMP pair). With the
/// DEFAULT cap (4 passes) the tick resolves the glide in pass 1 and the
/// (d,e) bump in pass 2 — d freezes at 70 at iteration 2. With
/// `resolve: { maxPasses: 1 }` only ONE pair resolves per tick: the
/// (d,e) bump is DEFERRED — d steps one further (80 at iteration 2, the
/// frozen hold of the default scene — the contact stands but did not
/// resolve within the tick) before the contact resolves and d resumes
/// (final 120 vs the default 100).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_max_passes_one_it_should_defer_the_second_pair_resolution_by_a_tick() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .AddFileToArchive("module/marker_gold.png", "marker_gold.png")
            .EnsureDllAccessible().ProcessArchive();
        await AttachUiScene();

        RuntimeInterop.emitAction("move-queue", "{}");

        // Iteration 2: the default cap would have frozen d at 70 (the
        // glide + the bump both resolved in the tick); maxPasses 1
        // defers the (d,e) bump — d steps one further (80).
        for (var i = 0; i < 2; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        var d = Pos("unit-d");
        GD.Print($"[Stage35 MaxPassesOne] iteration 2: unit-d = ({d.X}, {d.Y})");
        Assertions.AssertThat(d.X == 80.0)
            .OverrideFailureMessage($"maxPasses 1 did not defer the bump (d at iteration 2; the default cap freezes at 70): {d.X}")
            .IsTrue();

        // The contact resolves on the following ticks: d resumes and the
        // tenth application lands d at 120 (the default scene's final is
        // 100).
        for (var i = 0; i < 8; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        var final = Pos("unit-d");
        GD.Print($"[Stage35 MaxPassesOne] final: unit-d = ({final.X}, {final.Y})");
        Assertions.AssertThat(final.X == 120.0)
            .OverrideFailureMessage($"the knobbed queue did not resume to the expected final (120): {final.X}")
            .IsTrue();
    }
}
