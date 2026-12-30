using System.Runtime.InteropServices;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_35.FootprintContract;

/// <summary>
/// Stage_35 — the mover footprint contract (decision 3): the ghost's
/// getArea returns the EMPTY list, so the ghost registers no area — the
/// first advance() must THROW the decision-3 error (no silent point-size
/// fallback):
///   runtime.extensions: collision "world": mover "ghost" registers
///   no area (getArea) — every mover needs a footprint
/// The instrumented-eval pattern (the Stage_34 idiom): the module's
/// probe action try/catches the advance and commits the caught message
/// to the entity's text map ("overlapProbe"-style); the C# side pins the
/// string. The goal itself lands (moveGoalX written by the goal callback
/// BEFORE the throw) but the mover never moves.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_mover_without_a_footprint_it_should_throw_the_footprint_contract_error() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .EnsureDllAccessible().ProcessArchive();
        await AttachUiScene();

        RuntimeInterop.emitAction("probe-ghost", "{}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        var message = RuntimeInterop.GetEntityTextMapValue("ghost", "probeError");
        GD.Print($"[Stage35 MoverWithoutFootprint] probe = \"{message}\"");
        // The decision-3 message verbatim — but the FFI text map marshals
        // as ANSI (RuntimeInterop.GetEntityTextMapValue ->
        // Marshal.PtrToStringAnsi), so the em dash arrives as its system
        // code-page mojibake. Pin against the SAME round-trip of the real
        // message (code-page independent).
        const string Real = "runtime.extensions: collision \"world\": mover \"ghost\" registers no area (getArea) — every mover needs a footprint";
        var bytes = System.Text.Encoding.UTF8.GetBytes(Real);
        var gch = GCHandle.Alloc(bytes, GCHandleType.Pinned);
        var expected = Marshal.PtrToStringAnsi(gch.AddrOfPinnedObject())!;
        gch.Free();
        Assertions.AssertThat(message).IsEqual(expected);

        // The goal callback ran (the order landed) but the mover never
        // moved (the throw precedes the step).
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("ghost", "moveGoalX")).IsEqual("100");
        var entity = EntityInterop.GetEntityById("ghost")!;
        Assertions.AssertThat((entity.X, entity.Y) == (0.0, 0.0))
            .OverrideFailureMessage($"the ghost moved without a footprint: ({entity.X}, {entity.Y})")
            .IsTrue();
    }
}
