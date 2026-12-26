using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_29.Collision.HeadOnHold;

[TestSuite]
public partial class TestClass : Steps {
    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    static (double X, double Y) hold1Of() { var e = EntityInterop.GetEntityById("unit-1")!; return (e.X, e.Y); }
    static (double X, double Y) hold2Of() { var e = EntityInterop.GetEntityById("unit-2")!; return (e.X, e.Y); }

    static string GoalX(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moveGoalX");

    [TestCategory("Stage_29")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_perfectly_head_on_pair_it_should_both_hold_in_the_documented_deadlock() {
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
        // green (determinism). The "deadlock" label is the terminal state
        // — the LAST captured iteration (printed as a console note and
        // mapped in testIndex.md).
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

        // Both units walk the same lane, 180° head-on. (One action per
        // iteration: the effect input stash is keyed by effect NAME, so
        // back-to-back emissions of the same effect would overwrite.)
        RuntimeInterop.emitAction("move-1", "{\"x\":432,\"y\":192}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-00
        RuntimeInterop.emitAction("move-2", "{\"x\":0,\"y\":192}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-01

        // Run until the pair meets: unit-1 (48t+..., 192), unit-2 closing. The
        // contact forms when they become adjacent (|dx| = 48): no tangent
        // exists, so BOTH hold.
        var met = false;
        for (var t = 0; t < 8; t++) {
            var (p1, p2) = (Pos("unit-1"), Pos("unit-2"));
            if (Math.Abs(p1.X - p2.X) <= 48.0) { met = true; break; }
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            CaptureIter(); // every approach tick; the met state is the one captured by the last executed iteration
        }
        Assertions.AssertThat(met).IsTrue();
        var (hold1, hold2) = (hold1Of(), hold2Of());

        // The documented v1 deadlock: both hold — five further iterations
        // change nothing (the pair is skipped while both are frozen), and
        // neither unit arrives.
        for (var t = 0; t < 5; t++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            Assertions.AssertThat(Pos("unit-1") == hold1).IsTrue();
            Assertions.AssertThat(Pos("unit-2") == hold2).IsTrue();
            CaptureIter(); // every frozen tick
        }
        Assertions.AssertThat(GoalX("unit-1")).IsNotEqual("");
        Assertions.AssertThat(GoalX("unit-2")).IsNotEqual("");

        // PER-NODE VIEWPORT — "deadlock" (= the LAST captured iteration,
        // iter-N below) per-node invariants: the board crop shows the
        // frozen pair in contact on lane y=192 (unit-1 red left of unit-2
            // blue), both gold goal markers live at the lane ends (432,192) and
            // (0,192).
        GD.Print($"[label] deadlock = iter-{(iter - 1):D2}");
        scene.AssertPanelThat("board")
            .ViewportIsSize(480, 480)
            .HasChildPanelNamed("marker-unit-1", c => c
                .IsPositionEqual((float)hold1.Item1, (float)hold1.Item2)
                .ViewportIsSize(96, 96))
            .HasChildPanelNamed("marker-unit-2", c => c
                .IsPositionEqual((float)hold2.Item1, (float)hold2.Item2)
                .ViewportIsSize(96, 96));
    }
}
