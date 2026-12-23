using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.PrecisionCasting;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_24")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_precision_casts_they_should_convert_values_without_loss() {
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
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "addX")).IsEqual("2");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "addY")).IsEqual("-1");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "setX")).IsEqual("4");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "setY")).IsEqual("-4");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "length")).IsEqual("5");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "distance")).IsEqual("5");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "unitLength")).IsEqual("1");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "worldX")).IsEqual("1");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "worldY")).IsEqual("1");
    }
}
