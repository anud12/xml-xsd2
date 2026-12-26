using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_29.Collision.ConfigSpeed;

[TestSuite]
public partial class TestClass : Steps {
    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    static string GoalX(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moveGoalX");

    [TestCategory("Stage_29")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_config_speed_lambda_and_no_override_it_should_feed_the_per_tick_rate() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_green.png", "marker_green.png")
            .AddFileToArchive("module/marker_gold.png", "marker_gold.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // Command the walk: (0,0) -> (288,0). The config speed lambda (144/tick)
        // is the rate source — no per-order override.
        RuntimeInterop.emitAction("move-1", "{\"x\":288,\"y\":0}");

        // ---- per-iteration visual trace -----------------------------
        // ONE crop set per walk iteration: expected/iter-<NN>/ (NN
        // zero-padded) holds the board window crop (board.png) plus one
        // crop per marker node (marker-<id>.png) and goal node
        // (goal-<id>.png). Refgen-on-missing: the first run saves the
        // missing PNGs and passes; a second run WITHOUT refgen must be
        // green (determinism). The old single-shot "state" label is
        // iter-00 (mapping documented in testIndex.md).
        var iter = 0;
        void CaptureIter() {
            var dir = $"expected/iter-{iter:D2}";
            scene.AssertPanelThat("board")
                .ViewportMatches($"{dir}/board.png")
                .HasChildPanelNamed("marker-map", c => c.ViewportMatches($"{dir}/marker-map.png"))
                .HasChildPanelNamed("marker-unit-1", c => c.ViewportMatches($"{dir}/marker-unit-1.png"))
                .HasChildPanelNamed("goal-unit-1", c => c.ViewportMatches($"{dir}/goal-unit-1.png"));
            iter++;
        }

        // t0: 144 world units in one tick.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Pos("unit-1") == (144.0, 0.0)).IsTrue();
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("288");

        // The "state" label's per-node invariants (= iter-00): after the
        // first tick the unit-1 marker (red) sits at (144,0) and its
            // gold goal marker is live at (288,0).
        scene.AssertPanelThat("board")
            .ViewportIsSize(480, 480)
            .HasChildPanelNamed("marker-unit-1", c => c.IsPositionEqual(144, 0).ViewportIsSize(96, 96))
            .HasChildPanelNamed("goal-unit-1", c => c.IsPositionEqual(288, 0).ViewportIsSize(96, 96));
        CaptureIter();

        // t1: the clamped final landing at 288 (no overshoot); arrival.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Pos("unit-1") == (288.0, 0.0)).IsTrue();
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");
        CaptureIter(); // iter-01: arrived; the goal marker is parked off-board.
    }
}
