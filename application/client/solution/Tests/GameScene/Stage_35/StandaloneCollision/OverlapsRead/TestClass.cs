using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_35.StandaloneCollision.OverlapsRead;

/// <summary>
/// Stage_35 — the overlaps() read op (feature/collision-extension,
/// decisions 6 + 12).
///
/// unit-1 marches into unit-2 — the SEPARATELY CONFIGURED blocker at
/// (24, 0) (its own stamped collision world's isStatic holds, so its
/// footprint blocks): the pair overlaps at the snapshot (the 24-unit
/// gap is under the 32-unit contact distance) and the contact STANDS.
/// The march chord (0,0) -> (40,0) starts INSIDE the blocker's
/// footprint-inflated rect — the arrival-landing guard rests the landing
/// at the start (the chord never lands — the documented hold). While
/// the contact stands, `overlaps()` on BOTH entities reports the other's
/// id — asserted through the READ-ONLY view (the read op works in every
/// phase; the module probes it via `withReadOnlyExtensions`). When
/// unit-2 retreats the cause contact prunes (the retreat's second
/// advance re-ticks the world) and the read CLEARS.
///
/// The march and the retreat ride a minimal pathfinding declaration
/// (setGoal/advance) over the SAME collision world (decision 12 —
/// movement is pathfinding-only; the collision family itself stays
/// all-read). The probe commits the contact ids to the entity's text
/// map (`overlapProbe`) — the C# side pins the strings.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    static string Probe(string id) => RuntimeInterop.GetEntityTextMapValue(id, "overlapProbe");

    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_march_into_a_blocker_it_should_report_and_clear_overlaps() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .EnsureDllAccessible().ProcessArchive();
        await AttachUiScene();

        // The march: unit-1 -> (40, 0) INTO the blocker at (24, 0) — the
        // chord starts inside the blocker's expanded rect (the goal rides
        // the contact zone).
        RuntimeInterop.emitAction("move-1", "{\"x\":40,\"y\":0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The hold: the arrival-landing guard rested unit-1 at its start —
        // the chord (40, 0) never landed (the documented hold).
        var u1 = Pos("unit-1");
        GD.Print($"[Stage35 OverlapsRead] unit-1 = ({u1.X}, {u1.Y})");
        Assertions.AssertThat(u1 == (0.0, 0.0))
            .OverrideFailureMessage($"the contact did not hold unit-1 at (0, 0): wrote {u1}")
            .IsTrue();

        // The contact stands: overlaps() reports the other's id on BOTH
        // entities (the read op from the read-only view — every phase).
        RuntimeInterop.emitAction("probe-1", "{}");
        RuntimeInterop.emitAction("probe-2", "{}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        GD.Print($"[Stage35 OverlapsRead] probes: unit-1=\"{Probe("unit-1")}\" unit-2=\"{Probe("unit-2")}\"");
        Assertions.AssertThat(Probe("unit-1")).IsEqual("unit-2");
        Assertions.AssertThat(Probe("unit-2")).IsEqual("unit-1");

        // The resolution: unit-2 retreats to (260, 0) — the retreat's
        // second advance re-ticks the world, the cause contact prunes
        // (the pair no longer overlaps) and the read CLEARS.
        RuntimeInterop.emitAction("retreat-2", "{\"x\":260,\"y\":0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Pos("unit-2") == (260.0, 0.0))
            .OverrideFailureMessage($"the retreat did not land: wrote {Pos("unit-2")}")
            .IsTrue();

        RuntimeInterop.emitAction("probe-1", "{}");
        RuntimeInterop.emitAction("probe-2", "{}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        GD.Print($"[Stage35 OverlapsRead] cleared probes: unit-1=\"{Probe("unit-1")}\" unit-2=\"{Probe("unit-2")}\"");
        Assertions.AssertThat(Probe("unit-1")).IsEqual("");
        Assertions.AssertThat(Probe("unit-2")).IsEqual("");
    }
}
