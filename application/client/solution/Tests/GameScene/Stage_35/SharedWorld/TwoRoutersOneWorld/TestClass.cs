using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_35.SharedWorld;

/// <summary>
/// Stage_35 — decision 2 (the shared contact table): TWO pathfinding
/// declarations ("route" — the leader at 10 units/tick, "trail" — the
/// follower at 14 units/tick) reference ONE collision world. The
/// follower catches the leader up (contact distance 32), BUMPS it from
/// the OTHER declaration and freezes behind it; the leader keeps
/// marching (a mover is out of the leader's sweep set), the separation
/// prunes the contact and the follower RESUMES — bump-wait-release
/// ACROSS declarations. The leader stops at (160, 0) (its route clears —
/// it is no longer contactable) and the follower walks the freed lane
/// past the stopped leader to (240, 0).
///
/// Pre-extraction the contact table keyed on the PATHFINDING instance —
/// two declarations could not see each other's movers at all (the
/// follower would have walked THROUGH the leader).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 60_000)]
    [RequireGodotRuntime]
    public async Task Given_two_routers_on_one_collision_world_it_should_bump_wait_and_release_across_declarations() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        RuntimeInterop.emitAction("move-both", "{}");

        var leader = Pos("unit-1");
        var follower = Pos("unit-2");
        var bumpWaitTick = -1;
        var stopSent = false;
        for (var i = 0; i < 40; i++) {
            var prevLeader = leader;
            var prevFollower = follower;
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            leader = Pos("unit-1");
            follower = Pos("unit-2");
            GD.Print($"[Stage35 TwoRouters] iter {i:D2}: leader=({leader.X}, {leader.Y}) follower=({follower.X}, {follower.Y})");

            // The bump-wait pin: the leader steps on while the follower
            // holds (the frozen contact) — the bump happened across the
            // two declarations' movers.
            if (bumpWaitTick < 0 && follower.X == prevFollower.X && leader.X - prevLeader.X >= 8.0 && follower.X < 160.0) {
                bumpWaitTick = i;
                // The DECISIVE visual moment capture (the Stage_29
                // comparison flow): the follower frozen behind the
                // marching leader. Refgen-on-missing; the second run
                // must match.
                scene.AssertPanelThat("board")
                    .ViewportIsSize(840, 240)
                    .ViewportMatches("expected/bump/board.png")
                    .HasChildPanelNamed("marker-unit-2", c => c.ViewportMatches("expected/bump/marker-unit-2.png"));
            }

            // The leader's stop: once it stands on (160, 0), clear its
            // goal (the Stage_29 BumpWaitRelease idiom) — the leader is
            // no longer contactable and the follower walks the freed
            // lane past it.
            if (!stopSent && leader == (160.0, 0.0)) {
                stopSent = true;
                RuntimeInterop.emitAction("stop-1", "{}");
            }
        }

        GD.Print($"[Stage35 TwoRouters] bump-wait tick = {bumpWaitTick}; final leader={leader} follower={follower}");
        Assertions.AssertThat(bumpWaitTick >= 0)
            .OverrideFailureMessage("the follower never bumped-waited behind the leader (no frozen tick)")
            .IsTrue();

        // The release: the separation pruned the contact and the
        // follower resumed — the leader stops at (160, 0) and the
        // follower walks the freed lane past the stopped leader to its
        // own goal (240, 0).
        Assertions.AssertThat(leader == (160.0, 0.0))
            .OverrideFailureMessage($"the leader did not stop at its goal (160, 0): {leader}")
            .IsTrue();
        Assertions.AssertThat(follower == (240.0, 0.0))
            .OverrideFailureMessage($"the follower never resumed past the leader to its goal: {follower}")
            .IsTrue();
    }
}
