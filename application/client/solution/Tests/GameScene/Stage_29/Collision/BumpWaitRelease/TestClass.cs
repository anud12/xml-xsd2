using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_29.Collision.BumpWaitRelease;

[TestSuite]
public partial class TestClass : Steps {
    static void AssertAt(string id, double x, double y) {
        var entity = EntityInterop.GetEntityById(id)!;
        Assertions.AssertThat(entity.X).IsEqual(x);
        Assertions.AssertThat(entity.Y).IsEqual(y);
    }

    static string GoalX(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moveGoalX");

    [TestCategory("Stage_29")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_faster_unit_behind_a_stopping_one_it_should_bump_wait_and_release() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_blue.png", "marker_blue.png")
            .AddFileToArchive("module/marker_green.png", "marker_green.png")
            .AddFileToArchive("module/marker_gold.png", "marker_gold.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // ---- per-iteration visual trace -----------------------------
        // ONE crop set per walk iteration: expected/iter-<NN>/ (NN
        // zero-padded) holds the board window crop (board.png) plus one
        // crop per marker node (marker-<id>.png) and goal node
        // (goal-<id>.png). Refgen-on-missing: the first run saves the
        // missing PNGs and passes; a second run WITHOUT refgen must be
        // green (determinism). Label -> iteration mapping (documented in
        // testIndex.md): "bump" = iter-05, "released" = iter-08.
        var iter = 0;
        void CaptureIter() {
            var dir = $"expected/iter-{iter:D2}";
            scene.AssertPanelThat("board")
                .ViewportMatches($"{dir}/board.png")
                .HasChildPanelNamed("marker-map", c => c.ViewportMatches($"{dir}/marker-map.png"))
                .HasChildPanelNamed("marker-unit-1", c => c.ViewportMatches($"{dir}/marker-unit-1.png"))
                .HasChildPanelNamed("marker-unit-2", c => c.ViewportMatches($"{dir}/marker-unit-2.png"))
                .HasChildPanelNamed("goal-unit-1", c => c.ViewportMatches($"{dir}/goal-unit-1.png"))
                .HasChildPanelNamed("goal-unit-2", c => c.ViewportMatches($"{dir}/goal-unit-2.png"));
            iter++;
        }

        // Start positions (world px): unit-1 off-lane at (240,96), unit-2 at (0,0).
        AssertAt("unit-1", 240, 96);
        AssertAt("unit-2", 0, 0);

        // unit-2 crosses the y=0 lane (world px) FIRST: its route resolves while the
        // lane is clear (unit-1 stands off-lane), so the stored polyline is
        // the straight lane. (One action per iteration: the effect input
        // stash is keyed by effect NAME, so back-to-back emissions of the
        // same effect would overwrite.)
        RuntimeInterop.emitAction("move-2", "{\"x\":432,\"y\":0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertAt("unit-2", 48, 0);
        CaptureIter(); // iter-00

        // unit-1 walks SOUTH into the lane and stops at (240,0).
        RuntimeInterop.emitAction("move-1", "{\"x\":240,\"y\":0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertAt("unit-1", 240, 48);
        AssertAt("unit-2", 96, 0);
        CaptureIter(); // iter-01

        // t2: unit-1 arrived at (240,0) (the goal keys are removed by the
        // goal-empty fire); unit-2 closes to (144,0).
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertAt("unit-1", 240, 0);
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");
        AssertAt("unit-2", 144, 0);
        CaptureIter(); // iter-02

        // t3: unit-2 adjacent to the stopped unit-1 — the contact forms on
        // the next tick's pipeline.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertAt("unit-2", 192, 0);
        CaptureIter(); // iter-03

        // t4 + t5: the WAIT — unit-2 bumps the stopped unit-1 and holds at
        // (192,0) (a solo unit-2 would be at (240,0)/(288,0) here).
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertAt("unit-2", 192, 0);
        CaptureIter(); // iter-04
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertAt("unit-2", 192, 0);
        Assertions.AssertThat(GoalX("unit-2")).IsEqual("432");
        CaptureIter(); // iter-05 == the "bump" label

        // PER-NODE VIEWPORT — "bump" (= iter-05) per-node invariants: the
        // board crop shows unit-2 (blue) in contact with the stopped
        // unit-1 (red) on lane y=0; unit-2's gold goal marker is live at
        // (9,0) while unit-1's has cleared (parked off-board).
        scene.AssertPanelThat("board")
            .ViewportIsSize(480, 480)
            .HasChildPanelNamed("marker-unit-1", c => c.IsPositionEqual(240, 0).ViewportIsSize(96, 96))
            .HasChildPanelNamed("marker-unit-2", c => c.IsPositionEqual(192, 0).ViewportIsSize(96, 96))
            .HasChildPanelNamed("goal-unit-2", c => c.IsPositionEqual(432, 0));

        // RELEASE: the stop order clears unit-1's goal — unit-1 is no longer
        // contactable, the cause contact prunes and unit-2 resumes, walking
        // through the inert unit-1's cell. The RELEASE TICK renders the hold
        // (192, 0); the resume steps start on the NEXT iteration.
        RuntimeInterop.emitAction("stop-1");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-06
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-07
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-08 == the "released" label
        var x2 = EntityInterop.GetEntityById("unit-2")!.X;
        Assertions.AssertThat(x2 >= 288.0).IsTrue();
        AssertAt("unit-1", 240, 0);

        // PER-NODE VIEWPORT — "released" (= iter-08) per-node invariant:
        // unit-2 (blue) has resumed past the inert unit-1 (red); the
        // walk-through overlap of the two 0.5-alpha checkers is the
        // visual proof of the release.
        scene.AssertPanelThat("board")
            .HasChildPanelNamed("marker-unit-2", c => c.IsPositionEqual((float)x2, 0));

        // The walk completes: unit-2 arrives at (432,0).
        for (var i = 0; i < 4; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            CaptureIter(); // iter-09 …
            if (GoalX("unit-2") == "") break;
        }
        AssertAt("unit-2", 432, 0);
        Assertions.AssertThat(GoalX("unit-2")).IsEqual("");
    }
}
