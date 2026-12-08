using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.ActionRequestAdd;

[TestSuite]
public partial class TestClass : Steps {
    [TestCase]
    [RequireGodotRuntime]
    public async Task ActionRequestAdd() {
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
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velX")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velY")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velX")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velY")).IsEqual("0");
        RuntimeInterop.RunIteration(1);
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velX")).IsEqual("1");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velY")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velX")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velY")).IsEqual("0");
    }
}
