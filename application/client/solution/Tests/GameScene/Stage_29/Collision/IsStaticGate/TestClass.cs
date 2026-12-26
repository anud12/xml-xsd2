using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_29.Collision.IsStaticGate;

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
    public async Task Given_a_static_with_and_without_the_encounter_condition_it_should_block_and_pass_through() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_blue.png", "marker_blue.png")
            .AddFileToArchive("module/marker_green.png", "marker_green.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .AddFileToArchive("module/marker_gold.png", "marker_gold.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // ---- per-iteration visual trace -----------------------------
        // ONE crop set per walk iteration: expected/iter-<NN>/ (NN
        // zero-padded) holds the board window crop (board.png) plus one
        // crop per marker node (marker-<id>.png) and goal node
        // (goal-<id>.png). Refgen-on-missing: the first run saves the
        // missing PNGs and passes; a second run WITHOUT refgen must be
        // green (determinism). The old single-shot "state" label is the
        // terminal state — the LAST captured iteration (printed as a
        // console note and mapped in testIndex.md).
        var iter = 0;
        void CaptureIter() {
            var dir = $"expected/iter-{iter:D2}";
            scene.AssertPanelThat("board")
                .ViewportMatches($"{dir}/board.png")
                .HasChildPanelNamed("marker-map", c => c.ViewportMatches($"{dir}/marker-map.png"))
                .HasChildPanelNamed("marker-unit-1", c => c.ViewportMatches($"{dir}/marker-unit-1.png"))
                .HasChildPanelNamed("marker-unit-2", c => c.ViewportMatches($"{dir}/marker-unit-2.png"))
                .HasChildPanelNamed("marker-rock-a", c => c.ViewportMatches($"{dir}/marker-rock-a.png"))
                .HasChildPanelNamed("marker-rock-b", c => c.ViewportMatches($"{dir}/marker-rock-b.png"))
                .HasChildPanelNamed("goal-unit-1", c => c.ViewportMatches($"{dir}/goal-unit-1.png"))
                .HasChildPanelNamed("goal-unit-2", c => c.ViewportMatches($"{dir}/goal-unit-2.png"));
            iter++;
        }

        // unit-1 walks the y=0 lane PAST rock-a (192,0) — whose own config's
        // isStatic holds — and must detour around its footprint; unit-2
        // walks the y=192 lane PAST rock-b (192,192), which the shared verdict
        // lets through — straight over its cell. (One action per iteration:
        // the effect input stash is keyed by effect NAME.)
        RuntimeInterop.emitAction("move-1", "{\"x\":384,\"y\":0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-00
        RuntimeInterop.emitAction("move-2", "{\"x\":384,\"y\":192}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-01

        var steppedOnRockA = false;
        var walkedOverRockB = false;
        for (var t = 0; t < 14; t++) {
            var (p1, p2) = (Pos("unit-1"), Pos("unit-2"));
            // The BLOCKING rock: unit-1 never stands on (192,0) (the route detours
            // around the footprint-inflated obstacle).
            if (p1 == (192.0, 0.0)) steppedOnRockA = true;
            // The PASS-THROUGH rock: unit-2 stands on (192,192) at some tick.
            if (p2 == (192.0, 192.0)) walkedOverRockB = true;
            if (GoalX("unit-1") == "" && GoalX("unit-2") == "") break;
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            CaptureIter(); // every walk tick; the terminal state is the one captured by the last executed iteration
        }
        Assertions.AssertThat(steppedOnRockA).IsFalse();
        Assertions.AssertThat(walkedOverRockB).IsTrue();

        // Both walks complete.
        for (var i = 0; i < 6; i++) {
            if (GoalX("unit-1") == "" && GoalX("unit-2") == "") break;
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            CaptureIter();
        }
        Assertions.AssertThat(Pos("unit-1") == (384.0, 0.0)).IsTrue();
        Assertions.AssertThat(Pos("unit-2") == (384.0, 192.0)).IsTrue();
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");
        Assertions.AssertThat(GoalX("unit-2")).IsEqual("");

        // PER-NODE VIEWPORT — "state" (= the LAST captured iteration,
        // iter-N below) per-node invariants: both walks complete —
        // unit-1 (red) at (384,0) past rock-a (amber), unit-2 (blue) at
            // (384,192) having stood on rock-b (purple); both gold goal markers
        // cleared (parked off-board).
        GD.Print($"[label] state = iter-{(iter - 1):D2}");
        scene.AssertPanelThat("board")
            .ViewportIsSize(480, 480)
            .HasChildPanelNamed("marker-rock-a", c => c.IsPositionEqual(192, 0).ViewportIsSize(96, 96))
            .HasChildPanelNamed("marker-rock-b", c => c.IsPositionEqual(192, 192).ViewportIsSize(96, 96))
            .HasChildPanelNamed("marker-unit-1", c => c.IsPositionEqual(384, 0).ViewportIsSize(96, 96))
            .HasChildPanelNamed("marker-unit-2", c => c.IsPositionEqual(384, 192).ViewportIsSize(96, 96));
    }
}
