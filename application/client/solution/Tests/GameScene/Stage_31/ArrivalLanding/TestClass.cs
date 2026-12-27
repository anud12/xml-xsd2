using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_31.ArrivalLanding;

/// <summary>
/// Stage_31 — arrival landing guard (corner-start chord).
///
/// DISCOVERED ISSUE: the penultimate step forward-clamped EXACTLY onto the
/// expanded-rect boundary/corner, then the final step's chord started at
/// tmin == 0 on BOTH axes (the corner start) and ALSO arrived — the route
/// cleared, the move schedule died (reoccurAfterMs saw active() absent) and
/// the overlapping rest stayed FOREVER (the live "MCV resting on the resource
/// patch" report: the goal-on-patch click). The sweep alone misses exactly
/// this chord: the forward-entry branch needs tmin > 0, the doorstep hold
/// needs tmax <= 1, and the "short step into the rect" escape (the §3b slide
/// clamps the written position back onto the face) only holds while the route
/// STAYS ACTIVE. FIXED by commit cf3e7961: collision::arrival_landing wired
/// at js_host_api/entity_access.rs — the guard pulls the landing back along
/// the chord to the largest safe t (the boundary touch), so the goal-on-patch
/// click rests on the doorstep instead of the patch.
///
/// Pin geometry (world px, i64 integer — decision 21; mirrors the Rust slab
/// pins `arrival_landing_guard_pins` / `goal_on_patch_lands_on_the_doorstep_never_inside`):
/// the mover (32x32, half 16) marches from (0,0) at 86 units/tick; the static
/// patch (32x32) sits at (200,0) (184..216 x -16..16); the expanded rect is
/// 168..232 x -32..32. The goal (210,0) is INSIDE the patch's right-edge
/// region: the penultimate step clamps exactly on the expanded west face
/// (168,-31), the final step starts on the corner (168,-32) — tmin == 0 on
/// BOTH axes — and traverses into the rect while arriving.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    // The expanded (footprint-inflated) rect: 168..232 x -32..32.
    const int ExpandedMinX = 168, ExpandedMaxX = 232;
    const int ExpandedMinY = -32, ExpandedMaxY = 32;
    // The patch footprint: 184..216 x -16..16.
    const int PatchMinX = 184, PatchMaxX = 216;
    const int PatchMinY = -16, PatchMaxY = 16;

    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    static string GoalX(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moveGoalX");

    /// True when the mover footprint (centre ± 16) STRICTLY overlaps the patch
    /// footprint interior — the §3b strict-overlap convention: the centre
    /// strictly inside the expanded rect is overlap; touching is NOT.
    static bool StrictlyOverlapsPatch(double x, double y) =>
        x > ExpandedMinX && x < ExpandedMaxX && y > ExpandedMinY && y < ExpandedMaxY;

    [TestCategory("Stage_31")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_goal_inside_the_patch_it_should_rest_touching_the_footprint_face() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // The DECISIVE visual moment capture (the Stage_29 comparison flow):
        // the board crop + the mover marker crop at the final touching-corner
        // rest (edges coincident, zero overlap — SCALE 2 renders the 4 px
        // touching seam). Refgen-on-missing; the second run must match.
        void CaptureRest() {
            scene.AssertPanelThat("board")
                .ViewportIsSize(520, 240)
                .ViewportMatches("expected/rest/board.png")
                .HasChildPanelNamed("marker-unit-1", c => c.ViewportMatches("expected/rest/marker-unit-1.png"));
        }

        // Command the walk onto the patch's right-edge region.
        RuntimeInterop.emitAction("move-1", "{\"x\":210,\"y\":0}");

        var trace = new List<(double X, double Y)>();
        for (var i = 0; i < 8; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            var pos = Pos("unit-1");
            trace.Add(pos);
            GD.Print($"[Stage31 trace] tick {i:D2}: ({pos.X}, {pos.Y}) goal={GoalX("unit-1")}");
            if (GoalX("unit-1") == "") {
                // The rest moment: the goal keys cleared — the mover rests on
                // the TOUCHING corner (post-fix) or overlaps the patch
                // forever (pre-fix: the rest wrote the goal (210,0)).
                GD.Print($"[label] rest = iter-{i:D2}");
                CaptureRest();
                break;
            }
        }

        // The march arrived (the goal keys cleared — the route died).
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");

        // The penultimate step clamped EXACTLY on the expanded-rect boundary:
        // the west face touch (168,-31) — x == 168 exactly. (Pre-fix the same
        // tick wrote the same clamp — the sweep branch is shared — but the
        // FINAL step below is the pinned difference.)
        Assertions.AssertThat(trace[1] == (168.0, -31.0))
            .OverrideFailureMessage($"the penultimate step did not clamp on the west face (168, -31): wrote {trace[1]}")
            .IsTrue();

        // The final rest: the corner-start chord (tmin == 0 on both axes)
        // ARRIVED with its unclamped end strictly inside the expanded rect —
        // the arrival-landing guard pulled the landing back to the TOUCHING
        // corner (168,-32): the mover's right edge (168+16 = 184) == the
        // patch's left edge (184) and the mover's top edge (-32+16 = -16) ==
        // the patch's bottom edge (-16) — exact-integer touching. Pre-fix
        // (no guard) the same step wrote the goal (210,0) — the mover rested
        // STRICTLY OVERLAPPING the patch forever (the dead schedule never
        // advances, so the §3b slide could never correct the write).
        Assertions.AssertThat(trace[^1] == (168.0, -32.0))
            .OverrideFailureMessage($"the rest did not land on the touching corner (168, -32): wrote {trace[^1]}")
            .IsTrue();
        var rest = trace[^1];
        Assertions.AssertThat(rest.X + 16.0 == PatchMinX && rest.Y + 16.0 == PatchMinY)
            .OverrideFailureMessage($"the rest does not touch the patch face (edges {rest.X + 16} / {rest.Y + 16} vs patch {PatchMinX} / {PatchMinY})")
            .IsTrue();

        // ZERO strictly-overlapping positions across the whole trace: the
        // centre never landed strictly inside the expanded rect.
        foreach (var (x, y) in trace)
            Assertions.AssertThat(!StrictlyOverlapsPatch(x, y))
                .OverrideFailureMessage($"written position ({x}, {y}) strictly overlaps the patch footprint")
                .IsTrue();

        // The dead schedule never advances: 5 further ticks are no-ops (the
        // rest stays at the touching corner; the goal keys stay cleared).
        var restPos = Pos("unit-1");
        for (var i = 0; i < 5; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        Assertions.AssertThat(Pos("unit-1") == restPos)
            .OverrideFailureMessage($"the dead schedule advanced the rest: {restPos} -> {Pos("unit-1")}")
            .IsTrue();
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");
    }
}