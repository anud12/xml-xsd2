using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_35.StandaloneCollision.MoveToWalk;

/// <summary>
/// Stage_35 — standalone collision: the walk lands exactly on the direct
/// chord and glides on the crossing chord (feature/collision-extension,
/// decisions 6 + 12).
///
/// The collision world stands ALONE as a declaration, but MOVEMENT is
/// pathfinding-only (decision 12 — the `moveTo` op is gone): the walk rides
/// a minimal pathfinding declaration (setGoal/advance — the Stage_29 move
/// idiom) over the SAME collision world, and the route's own `state.x/y`
/// commit the stepped positions. Pin geometry (world px, i64 integer —
/// decision 21; mirrors the cargo pin
/// `collision_standalone_world_walks_glides_and_reports_overlaps`):
/// 32x32 footprints (half 16) on the 260x120 board. unit-1 walks the
/// DIRECT chord (0,0) -> (120,0) — nothing in the path — and lands
/// EXACTLY (the arrival). unit-2's chord (0,24) -> (150,24) forward-
/// entries the rock's (160,24) footprint-inflated rect (128..192 x
/// -8..56 — the step end rests strictly inside it): the normal component
/// clamps to the EXACT touching (x = 128; the footprint's east edge
/// 128+16 = 144 == the rock's west face 144) while the target stays
/// strictly beyond — the pinned "contact present, chord clamped" rest.
/// ZERO strictly-overlapping positions across the trace (the §3b
/// strict-interior convention: touching is NOT overlap).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    // The rock's footprint-inflated (expanded) rect: 128..192 x -8..56.
    const int ExpandedMinX = 128, ExpandedMaxX = 192;
    const int ExpandedMinY = -8, ExpandedMaxY = 56;

    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_direct_chord_and_a_chord_crossing_a_rock_face_it_should_land_exactly_and_glide_touching() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // The DECISIVE visual moment capture (the Stage_29 comparison
        // flow): the board crop + the gliding unit's marker crop at the
        // face rest (the east edge coincident with the rock's west
        // face — SCALE 2 renders the 4 px touching seam). Refgen-on-
        // missing; the second run must match.
        void CaptureGlide() {
            scene.AssertPanelThat("board")
                .ViewportIsSize(520, 240)
                .ViewportMatches("expected/glide/board.png")
                .HasChildPanelNamed("marker-unit-2", c => c.ViewportMatches("expected/glide/marker-unit-2.png"));
        }

        // Both chords commit on the first tick (the route's first advance).
        RuntimeInterop.emitAction("move-1", "{\"x\":120,\"y\":0}");
        RuntimeInterop.emitAction("move-2", "{\"x\":150,\"y\":24}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // unit-1: the DIRECT chord — the landing is the goal EXACTLY
        // (the arrival; the route's state callbacks commit the step).
        var u1 = Pos("unit-1");
        GD.Print($"[Stage35 MoveToWalk] unit-1 = ({u1.X}, {u1.Y})");
        Assertions.AssertThat(u1 == (120.0, 0.0))
            .OverrideFailureMessage($"unit-1 did not land exactly on the goal (120, 0): wrote {u1}")
            .IsTrue();

        // unit-2: the GLIDE — the normal clamps to the exact touching
        // (x = 128) with the target (150 — inside the expanded rect, so
        // the unclamped end would rest ON the rock) strictly beyond: the chord
        // stays clamped at the face.
        var u2 = Pos("unit-2");
        GD.Print($"[Stage35 MoveToWalk] unit-2 = ({u2.X}, {u2.Y}) targetX={RuntimeInterop.GetEntityNumberMapValue("unit-2", "targetX")}");
        Assertions.AssertThat(u2 == (128.0, 24.0))
            .OverrideFailureMessage($"unit-2 did not clamp on the rock face (128, 24): wrote {u2}")
            .IsTrue();
        Assertions.AssertThat(u2.X + 16.0 == 144.0)
            .OverrideFailureMessage($"the glide does not touch the rock's west face (edge {u2.X + 16})")
            .IsTrue();
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-2", "targetX")).IsEqual("150");

        CaptureGlide();

        // The rest holds: 5 further iterations change nothing (both routes
        // settled — arrival cleared the route and the walk's active() gate
        // went dormant).
        for (var i = 0; i < 5; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        Assertions.AssertThat(Pos("unit-1") == (120.0, 0.0))
            .OverrideFailureMessage($"unit-1 drifted from the arrival: {Pos("unit-1")}")
            .IsTrue();
        Assertions.AssertThat(Pos("unit-2") == (128.0, 24.0))
            .OverrideFailureMessage($"unit-2 drifted from the face rest: {Pos("unit-2")}")
            .IsTrue();

        // ZERO strictly-overlapping positions: the centre never landed
        // strictly inside the rock's expanded rect (touching is NOT
        // overlap — the §3b rect convention).
        foreach (var id in new[] { "unit-1", "unit-2" }) {
            var (x, y) = Pos(id);
            Assertions.AssertThat(!(x > ExpandedMinX && x < ExpandedMaxX && y > ExpandedMinY && y < ExpandedMaxY))
                .OverrideFailureMessage($"{id} ({x}, {y}) strictly overlaps the rock footprint")
                .IsTrue();
        }
    }
}
