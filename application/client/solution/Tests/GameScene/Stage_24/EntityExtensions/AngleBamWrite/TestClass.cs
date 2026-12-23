using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.AngleBamWrite;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_24")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_angle_write_it_should_store_the_value() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        var btn = scene.Window("exercise")!;
        var pos = btn.GlobalPosition + new Vector2(1, 1);
        var ev = new InputEventMouseButton { Position = pos, GlobalPosition = pos, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left };
        runner.Scene().GetViewport().PushInput(ev);
        await runner.SimulateFrames(1);
        ev = (InputEventMouseButton)ev.Duplicate(); ev.Pressed = false;
        runner.Scene().GetViewport().PushInput(ev);
        RuntimeInterop.RunIteration(1);
        foreach (var (id, bam, deg, x, y) in new[] {
            ("bam_quarter", "16384", "90", "0", "5"),
            ("bam_diag", "8192", "45", "7", "7"),
            ("deg_down", "49152", "270", "0", "-3"),
            ("deg_left", "32768", "180", "-4", "0"),
            ("deg_diag", "8192", "45", "7", "7"),
            ("same_value", "16384", "90", "0", "6"),
            ("callback", "49152", "270", "0", "-3"),
        }) {
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "bam")).IsEqual(bam);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "deg")).IsEqual(deg);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "x")).IsEqual(x);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "y")).IsEqual(y);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "cbx")).IsEqual(x);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "cby")).IsEqual(y);
        }
    }
}
