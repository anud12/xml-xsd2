using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_29.Collision.EdgeGlideResume;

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
    public async Task Given_a_crossing_pair_it_should_glide_on_the_picked_face_resume_and_rejoin() {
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
        // green (determinism). The data-driven "hold"/"rejoin" labels
        // and the "final" terminal state are printed as console notes
        // ([label] …) and mapped in testIndex.md.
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

        // Command both walks: unit-2 crossing from the north FIRST (one
        // action per iteration — the effect input stash is keyed by effect
        // NAME, so back-to-back emissions would overwrite), then unit-1
        // east along y=240.
        RuntimeInterop.emitAction("move-2", "{\"x\":144,\"y\":384}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-00
        RuntimeInterop.emitAction("move-1", "{\"x\":432,\"y\":240}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        CaptureIter(); // iter-01

        // Run the encounter and collect the per-tick positions. The test
        // asserts the glide INVARIANTS (robust to the route tiebreaks):
        //  - one unit freezes for at least two consecutive ticks mid-walk
        //    (the holder holds its forward progress);
        //  - during that window the footprints never phase into each other
        //    (the glider's normal coordinate is clamped to touching);
        //  - both units eventually arrive (the holder resumes; the glider
        //    re-resolves its walk to rejoin its goal).
        var history = new List<((double X, double Y), (double X, double Y))>();
        var goalHistory = new List<(string, string)>();
        // PER-NODE VISUAL TRACE: every iteration below captures a crop
        // set (board + all markers + all goals) under expected/iter-<NN>/.
        // The hold/rejoin LABELS are data-driven (the same condition the
        // frozen-window invariant below computes), so they land on the
        // same ticks whatever the route tiebreaks resolve to; the label
        // -> iteration mapping is printed as a console note. Refgen-on-
        // missing: the first run creates the expected PNGs, later runs
        // must match them.
        var holdShot = false;
        var rejoinShot = false;
        for (var t = 0; t < 16; t++) {
            history.Add((Pos("unit-1"), Pos("unit-2")));
            goalHistory.Add((GoalX("unit-1"), GoalX("unit-2")));
            if (goalHistory[^1].Item1 == "" && goalHistory[^1].Item2 == "") break;

            // "hold": the first tick where a unit is frozen mid-walk (its
            // position repeats while its goal key is live) — the frozen
            // pair in contact on the board crop.
            // "rejoin": the first tick after the hold where BOTH units
            // moved again (the holder resumed; the glider is re-resolving
            // its walk toward the shared goal).
            if (!holdShot && history.Count > 1) {
                var (cp1, cp2) = history[^1];
                var (qp1, qp2) = history[^2];
                var (qg1, qg2) = goalHistory[^2];
                var u1Held = cp1 == qp1 && qg1 != "" && cp1 != (0.0, 240.0) && cp1 != (432.0, 240.0);
                var u2Held = cp2 == qp2 && qg2 != "" && cp2 != (240.0, 0.0) && cp2 != (144.0, 384.0);
                if (u1Held || u2Held) {
                    holdShot = true;
                    // The held state S_t is the PREVIOUS iteration's capture.
                    GD.Print($"[label] hold = iter-{(iter - 1):D2}");
                }
            }
            else if (holdShot && !rejoinShot) {
                var (rc1, rc2) = history[^1];
                var (rq1, rq2) = history[^2];
                if (rc1 != rq1 && rc2 != rq2) {
                    rejoinShot = true;
                    GD.Print($"[label] rejoin = iter-{(iter - 1):D2}");
                }
            }

            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            CaptureIter(); // every tick of the encounter walk
        }

        // The frozen window: a unit whose position repeats for >= 2
        // consecutive ticks while it has NOT arrived (mid-walk hold). The
        // goal is read PER TICK (goalHistory) — a unit that arrived later in
        // the run still counts as held mid-walk.
        var frozenWindow = -1;
        var holds = 0;
        for (var i = 1; i < history.Count; i++) {
            var (p1, p2) = history[i];
            var (q1, q2) = history[i - 1];
            var (g1, g2) = goalHistory[i - 1];
            var u1Held = p1 == q1 && g1 != "" && p1 != (0.0, 240.0) && p1 != (432.0, 240.0);
            var u2Held = p2 == q2 && g2 != "" && p2 != (240.0, 0.0) && p2 != (144.0, 384.0);
            if (u1Held || u2Held) {
                // No interpenetration during the hold: the rendered
                // positions stay >= 96 apart on at least one axis (the
                // clamped normal axis holds the touching distance).
                var overlap = Math.Abs(p1.X - p2.X) < 96.0 && Math.Abs(p1.Y - p2.Y) < 96.0;
                Assertions.AssertThat(overlap).IsFalse();
                holds++;
                if (frozenWindow < 0) frozenWindow = i;
            }
        }
        Assertions.AssertThat(frozenWindow >= 0).IsTrue();
        // At least one held tick pair: the holder held its forward progress
        // across consecutive ticks.
        Assertions.AssertThat(holds >= 1).IsTrue();
        // The labelled viewport states were both reached (the captures
        // above executed exactly once each).
        Assertions.AssertThat(holdShot).IsTrue();
        Assertions.AssertThat(rejoinShot).IsTrue();

        // Both walks complete: the holder resumed and the glider rejoined.
        for (var i = 0; i < 8; i++) {
            if (GoalX("unit-1") == "" && GoalX("unit-2") == "") break;
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            CaptureIter();
        }
        var (u1, u2) = (Pos("unit-1"), Pos("unit-2"));
        Assertions.AssertThat(u1 == (432.0, 240.0)).IsTrue();
        Assertions.AssertThat(u2 == (144.0, 384.0)).IsTrue();
        Assertions.AssertThat(GoalX("unit-1")).IsEqual("");
        Assertions.AssertThat(GoalX("unit-2")).IsEqual("");

        // PER-NODE VIEWPORT — "final" (= the LAST captured iteration):
        // both walks complete — unit-1 (red) at (432,240), unit-2 (blue) at
            // (144,384); both gold goal markers cleared (parked off-board). The
        // terminal board crop is the last iter set (printed below).
        GD.Print($"[label] final = iter-{(iter - 1):D2}");
        scene.AssertPanelThat("board")
            .HasChildPanelNamed("marker-unit-1", c => c.IsPositionEqual(432, 240).ViewportIsSize(96, 96))
            .HasChildPanelNamed("marker-unit-2", c => c.IsPositionEqual(144, 384).ViewportIsSize(96, 96));
    }
}
