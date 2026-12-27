using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_30.SweptClamp;

/// <summary>
/// Stage_30 — swept clamp (CCD) stops tunneling.
///
/// DISCOVERED ISSUE: the discrete 103-unit ticks tunneled through the static
/// footprints — the §3b contact model only tested the TICK BOUNDARIES
/// (strict overlap of the written positions), so a step longer than the
/// footprint overlap window jumped the band clean from one side to the other
/// and the encounter never resolved. FIXED by commit 028fca16: the step chord
/// is now SWEPT against the footprint-inflated static rects
/// (application/runtime/src/js_host_api/entity_access.rs __nativePathAdvance +
/// src/state/collision.rs swept_clamp_*): a forward entry stops the step
/// exactly on the expanded boundary (exact-integer touching), a face-to-face
/// traversal HOLDS at the doorstep (t = 0), and the taut route's transient
/// corner clips (enter AND exit before the step end) are left alone.
///
/// Pin geometry (world px, i64 integer — decision 21; mirrors the Rust slab
/// pins `tunnel_stop_clamps_at_the_expanded_boundary_then_holds` /
/// `corner_clipping_chord_does_not_clamp_the_taut_detour` in collision.rs):
/// the mover is a 32x32 footprint (half 16) at (0,0); the static rock is a
/// 32x32 footprint centred on the line at (100,0); the footprint-inflated
/// (expanded) rect is 68..132 x -32..32; the 103-unit step EXCEEDS the
/// 64-unit overlap window (rock span 32 + mover span 32). The visibility
/// graph detours around the inflated rect (bending at its corners).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    const int ExpandedMinX = 68, ExpandedMaxX = 132;
    const int ExpandedMinY = -32, ExpandedMaxY = 32;

    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    static string GoalX(string id) => RuntimeInterop.GetEntityNumberMapValue(id, "moveGoalX");

    /// True when the mover footprint (centre ± 16) STRICTLY overlaps the rock
    /// footprint interior (84..116 x -16..16) — the §3b strict-overlap
    /// convention: the centre strictly inside the expanded rect is overlap;
    /// touching (centre on the expanded boundary) is NOT.
    static bool StrictlyOverlapsRock(double x, double y) =>
        x > ExpandedMinX && x < ExpandedMaxX && y > ExpandedMinY && y < ExpandedMaxY;

    /// True when the position lies exactly ON the expanded-rect boundary
    /// (exact-integer touching — the doorstep touch).
    static bool OnExpandedBoundary(double x, double y) =>
        (x == ExpandedMinX || x == ExpandedMaxX) && y >= ExpandedMinY && y <= ExpandedMaxY
        || (y == ExpandedMinY || y == ExpandedMaxY) && x >= ExpandedMinX && x <= ExpandedMaxX;

    /// Runs the march to (200,0) and records EVERY written position per tick
    /// until the goal keys clear (arrival) — the cap is generous. The optional
    /// per-tick hook fires AFTER the position is recorded (the visual capture
    /// moment: the view module's live-bound markers have already re-evaluated
    /// against the written position over the simulated frames).
    async Task<List<(double X, double Y)>> TraceMarch(string argsJson, int cap = 16,
        Action<int, (double X, double Y)>? onTick = null) {
        RuntimeInterop.emitAction("move-1", argsJson);
        var trace = new List<(double X, double Y)>();
        for (var i = 0; i < cap; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            var pos = Pos("unit-1");
            trace.Add(pos);
            GD.Print($"[Stage30 trace] tick {i:D2}: ({pos.X}, {pos.Y}) goal={GoalX("unit-1")}");
            onTick?.Invoke(i, pos);
            if (GoalX("unit-1") == "") break;
        }
        return trace;
    }

    /// The decisive-moment viewport capture (the Stage_29 comparison flow):
    /// the board crop + the mover marker crop at the current tick. The
    /// reference is auto-generated on the first run when missing
    /// (refgen-on-missing); the second run must match it byte-for-byte.
    void CaptureBoard(AssertScene scene, string dir) {
        scene.AssertPanelThat("board")
            .ViewportIsSize(480, 320)
            .ViewportMatches($"{dir}/board.png")
            .HasChildPanelNamed("marker-unit-1", c => c.ViewportMatches($"{dir}/marker-unit-1.png"));
    }

    /// <summary>
    /// The tunnel-stop pin (the pre-fix failure pin: step > window, obstacle
    /// centred on the line). The FIRST tick's step (103 > the 64-unit window,
    /// straight across the rock's band) would tunnel pre-fix — the tick-boundary
    /// contact model is blind to a chord that crosses the band mid-step — so
    /// the sweep clamps it EXACTLY on the expanded-rect west face (68, -23):
    /// the doorstep touch. Pre-fix the same tick wrote the unclamped
    /// south-face landing (96, -32) and the next tick flew to (193, -4),
    /// jumping the whole band without ever resolving the encounter.
    /// </summary>
    [TestCategory("Stage_30")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_step_larger_than_the_overlap_window_it_should_clamp_at_the_doorstep_not_tunnel() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // The DECISIVE visual moment: tick 0 — the swept clamp has landed
        // the mover on the expanded west face (the doorstep). The board
        // crop shows the mover marker TOUCHING the rock marker's west
        // edge (exact-integer touching at SCALE 2: the 4 px seam); the
        // pre-fix unclamped (96, -32) renders a clearly different board.
        var trace = await TraceMarch("{\"x\":200,\"y\":0}", onTick: (i, p) => {
            if (i == 0) {
                GD.Print("[label] doorstep = iter-00");
                CaptureBoard(scene, "expected/doorstep");
            }
        });

        // The march arrives (the detour completes; the goal keys clear).
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");

        // The tunnel-stop landing: the first written position is the swept
        // clamp on the west face — EXACT integer touching (x == 68), not the
        // pre-fix unclamped (96, -32).
        Assertions.AssertThat(trace[0] == (68.0, -23.0))
            .OverrideFailureMessage($"the tunneling step did not clamp on the doorstep (68, -23): wrote {trace[0]}")
            .IsTrue();

        // The taut route's corner clip (the bend at the inflated corner): the
        // step chord enters AND exits the expanded rect before the step ends,
        // so the written position lands CLEAR (no clamp — the documented
        // transient corner-clip escape). Pre-fix the same tick flew to
        // (193, -4) from the unclamped (96, -32) start.
        Assertions.AssertThat(trace[1] == (165.0, -16.0))
            .OverrideFailureMessage($"the corner-clip tick did not land clear (165, -16): wrote {trace[1]}")
            .IsTrue();

        // No written position EVER strictly overlaps the rock footprint
        // interior (the centre never lands strictly inside the expanded rect).
        foreach (var (x, y) in trace)
            Assertions.AssertThat(!StrictlyOverlapsRock(x, y))
                .OverrideFailureMessage($"written position ({x}, {y}) strictly overlaps the rock footprint")
                .IsTrue();

        // The march touches the expanded boundary: the doorstep landing rests
        // EXACTLY on it (exact-integer touching), never a pass-through.
        Assertions.AssertThat(OnExpandedBoundary(trace[0].X, trace[0].Y))
            .OverrideFailureMessage($"the doorstep landing ({trace[0].X}, {trace[0].Y}) is not on the expanded boundary")
            .IsTrue();

        // The final landing is the goal itself (arrival snap, clear of the rock).
        Assertions.AssertThat(trace[^1] == (200.0, 0.0)).IsTrue();
    }

    /// <summary>
    /// The tangent-glide pin: the SAME geometry ordered at 48 units/tick (a
    /// step INSIDE the overlap window) — the march walks the detour's face
    /// legs: it clamps onto the expanded corner (68, -32 — exact touching),
    /// then GLIDES along the rock's south face with the normal (y) clamped to
    /// the exact-integer touching value (-32) while the tangent (x) keeps its
    /// progress, then escapes the corner band diagonally and arrives. The
    /// glide keeps the footprint touching — never overlapping — for the whole
    /// face walk.
    /// </summary>
    [TestCategory("Stage_30")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_tangent_route_bend_it_should_glide_with_the_normal_clamped_to_touching() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // The per-order speed override: 48 units/tick (inside the window).
        // The DECISIVE visual moment: the FIRST face-glide tick — the march
        // glides along the rock's south face with the normal clamped to the
        // exact touching value; the board crop shows the mover marker
        // touching (not overlapping) the rock marker's face. Pre-fix the
        // glide positions land elsewhere (the corner is never touched), so
        // the crop mismatches the reference.
        var glideCaptured = false;
        var trace = await TraceMarch("{\"x\":200,\"y\":0,\"speed\":48}", onTick: (i, p) => {
            if (!glideCaptured && p.Y == -32.0 && p.X > ExpandedMinX && p.X < ExpandedMaxX) {
                glideCaptured = true;
                GD.Print($"[label] glide = iter-{i:D2}");
                CaptureBoard(scene, "expected/glide");
            }
        });

        // The glide moment rendered (the capture fired at least once).
        Assertions.AssertThat(glideCaptured)
            .OverrideFailureMessage("the face-glide moment never rendered (no glide tick captured)")
            .IsTrue();

        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");

        // The corner clamp: the march touches the expanded corner exactly.
        Assertions.AssertThat(trace.Contains((68.0, -32.0)))
            .OverrideFailureMessage("the march never touched the expanded corner (68, -32)")
            .IsTrue();

        // The face glide: at least one written position runs along the south
        // face with the normal clamped to the EXACT touching value (y == -32)
        // strictly inside the face's x span — the tangent keeps its progress.
        Assertions.AssertThat(trace.Any(p => p.Y == -32.0 && p.X > ExpandedMinX && p.X < ExpandedMaxX))
            .OverrideFailureMessage("no face-glide position (y == -32 inside the face span) in the trace")
            .IsTrue();

        // No written position EVER strictly overlaps the rock footprint.
        foreach (var (x, y) in trace)
            Assertions.AssertThat(!StrictlyOverlapsRock(x, y))
                .OverrideFailureMessage($"written position ({x}, {y}) strictly overlaps the rock footprint")
                .IsTrue();

        // The final landing is the goal itself.
        Assertions.AssertThat(trace[^1] == (200.0, 0.0)).IsTrue();
    }
}