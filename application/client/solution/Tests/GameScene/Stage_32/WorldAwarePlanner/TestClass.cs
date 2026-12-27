using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_32.WorldAwarePlanner;

/// <summary>
/// Stage_32 — world-aware planner keeps detours in-world.
///
/// DISCOVERED ISSUE: the planner resolved routes WITHOUT world-awareness and
/// clamp_to_world FLATTENED the out-of-world detour corners onto the world
/// boundary — the route slid the mover ALONG the edge over the obstacle near
/// the edge/spawn. FIXED by commit 466bc408 (application/runtime/src/
/// js_executor/visibility.rs segment_in_world): every non-cached planner leg
/// must be FULLY COVERED by the world union (exact reduced-rational coverage
/// test), so an out-of-world leg is unusable and the route detours in-world.
///
/// Pin geometry (world px, i64 integer — decision 21): the world rect (the
/// board) spans 0..240 x 0..120; the static obstacle (32x32) is centred a
/// footprint-distance inside the bottom edge at (100,16) (84..116 x 0..32);
/// the mover (32x32) spawns at the world corner (0,0); the goal (200,0) lies
/// beyond the obstacle. The footprint-inflated rect is 68..132 x -16..48 —
/// its bottom corners (68,-16) / (132,-16) lie OUT OF WORLD. Pre-fix the
/// shorter bottom detour won the Dijkstra and the per-tick clamp_to_world
/// flattened its corners onto y=0: the mover slid ALONG the bottom edge
/// OVER the obstacle (its footprint strictly overlapping the patch mid-slide).
/// Post-fix the route bends over the inflated TOP corners (68,48)/(132,48) —
/// in-world — and never slides along the edge.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    // The world rect (the board): 0..240 x 0..120.
    const int WorldMaxX = 240, WorldMaxY = 120;
    // The obstacle footprint: 84..116 x 0..32.
    const int ObsMinX = 84, ObsMaxX = 116, ObsMinY = 0, ObsMaxY = 32;
    // The footprint-inflated (expanded) rect: 68..132 x -16..48.
    const int ExpandedMinX = 68, ExpandedMaxX = 132;
    const int ExpandedMinY = -16, ExpandedMaxY = 48;

    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    static string GoalX(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moveGoalX");

    /// True when the mover footprint (centre ± 16) STRICTLY overlaps the
    /// obstacle footprint interior — the centre strictly inside the expanded
    /// rect is overlap; touching is NOT.
    static bool StrictlyOverlapsObstacle(double x, double y) =>
        x > ExpandedMinX && x < ExpandedMaxX && y > ExpandedMinY && y < ExpandedMaxY;

    [TestCategory("Stage_32")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_obstacle_at_the_world_edge_it_should_bend_the_detour_in_world_not_along_the_edge() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_blue.png", "marker_blue.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // The DECISIVE visual moment capture (the Stage_29 comparison flow):
        // the board crop + the mover marker crop at the FIRST tick past the
        // obstacle's west edge (the in-world bend leg). Post-fix the route
        // BENDS over the obstacle's inflated TOP corners IN-WORLD (the
        // mover marker rides above the obstacle marker's top edge, inside
        // the world rect); pre-fix the flattened bottom detour slides the
        // mover ALONG the bottom edge over the obstacle (y == 0) — the
        // SAME tick renders the mover at the world's bottom edge, a clearly
        // different board crop.
        void CaptureBend() {
            scene.AssertPanelThat("board")
                .ViewportIsSize(480, 240)
                .ViewportMatches("expected/bend/board.png")
                .HasChildPanelNamed("marker-unit-1", c => c.ViewportMatches("expected/bend/marker-unit-1.png"));
        }

        // Command the march from the spawn corner to beyond the obstacle.
        RuntimeInterop.emitAction("move-1", "{\"x\":200,\"y\":0}");

        var trace = new List<(double X, double Y)>();
        var bendCaptured = false;
        for (var i = 0; i < 12; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            var pos = Pos("unit-1");
            trace.Add(pos);
            GD.Print($"[Stage32 trace] tick {i:D2}: ({pos.X}, {pos.Y}) goal={GoalX("unit-1")}");
            if (!bendCaptured && pos.X > ObsMinX) {
                bendCaptured = true;
                GD.Print($"[label] bend = iter-{i:D2}");
                CaptureBend();
            }
            if (GoalX("unit-1") == "") break;
        }

        // The bend moment rendered (the capture fired at least once).
        Assertions.AssertThat(bendCaptured)
            .OverrideFailureMessage("the over-obstacle bend moment never rendered (no tick over the obstacle's span)")
            .IsTrue();

        // The detour completes: the march arrives at the goal.
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");

        // (1) EVERY written position is inside the world rect.
        foreach (var (x, y) in trace)
            Assertions.AssertThat(x >= 0 && x <= WorldMaxX && y >= 0 && y <= WorldMaxY)
                .OverrideFailureMessage($"written position ({x}, {y}) lies outside the world rect")
                .IsTrue();

        // (2) No detour leg is flattened onto the boundary: the route bends
        // over the obstacle's inflated TOP corner IN-WORLD — the march climbs
        // the inflated rect's west face ABOVE the obstacle's top edge before
        // crossing (the in-world bend), never sliding along the bottom edge
        // over the patch. (Pre-fix the flattened bottom detour slid the mover
        // at y == 0 across the obstacle's x span — its footprint strictly
        // overlapping the obstacle mid-slide.)
        Assertions.AssertThat(trace.Any(p => p.X == ExpandedMinX && p.Y > ObsMaxY))
            .OverrideFailureMessage("the route never climbed the inflated rect's west face above the obstacle (in-world bend)")
            .IsTrue();
        foreach (var (x, y) in trace)
            if (x > ObsMinX && x < ObsMaxX)
                Assertions.AssertThat(y > ObsMaxY)
                    .OverrideFailureMessage($"the mover slid along the edge over the obstacle at ({x}, {y})")
                    .IsTrue();

        // (3) The mover never slides along the edge over the patch: no
        // written position EVER strictly overlaps the obstacle footprint
        // (the centre never lands strictly inside the expanded rect).
        foreach (var (x, y) in trace)
            Assertions.AssertThat(!StrictlyOverlapsObstacle(x, y))
                .OverrideFailureMessage($"written position ({x}, {y}) strictly overlaps the obstacle footprint")
                .IsTrue();

        // (4) The final landing is the goal itself.
        Assertions.AssertThat(trace[^1] == (200.0, 0.0)).IsTrue();
    }
}