using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.AngleBamDecimals;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_24")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_decimal_angle_values_it_should_read_them_exactly() {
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
        foreach (var (id, bam, deg, deg2, deg13) in new[] {
            ("three_four", "9672", "53", "5312", "531298828125000"),
            ("northeast", "8192", "45", "4500", "450000000000000"),
        }) {
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "bam")).IsEqual(bam);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "deg")).IsEqual(deg);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "deg2")).IsEqual(deg2);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "deg13")).IsEqual(deg13);
        }
    }
}
