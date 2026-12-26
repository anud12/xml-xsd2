using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_29.Collision.MovingFlag;

[TestSuite]
public partial class TestClass : Steps {
    static string Moving(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moving");

    [TestCategory("Stage_29")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_the_isMoving_state_hook_it_should_track_the_moving_flag_per_step_and_clear() {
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

        // Before the command: the flag rests at 0.
        Assertions.AssertThat(Moving("unit-1")).IsEqual("0");

        // Command the walk: (0,0) -> (2,0).
        RuntimeInterop.emitAction("move-1", "{\"x\":2,\"y\":0}");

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

        // t0: the first movement step fires the hook with the flag value —
        // the published number is 1.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Moving("unit-1")).IsEqual("1");

        // The "state" label's per-node invariants (= iter-00): mid-walk
        // (the published flag is 1) the unit-1 marker (red) sits at cell
        // (1,0) with its gold goal marker live at (2,0).
        scene.AssertPanelThat("board")
            .ViewportIsSize(480, 480)
            .HasChildPanelNamed("marker-unit-1", c => c.IsPositionEqual(48, 0).ViewportIsSize(96, 96))
            .HasChildPanelNamed("goal-unit-1", c => c.IsPositionEqual(96, 0));
        CaptureIter();

        // t1: arrival — the goal-empty fire clears the walk and the flag
        // clears with it.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Moving("unit-1")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        CaptureIter(); // iter-01: arrived; the goal marker is parked off-board.
    }
}
