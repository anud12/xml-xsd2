using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.ActionEffectAdd;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_24")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_action_side_extension_write_it_should_add_the_extension_values() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        var btn = scene.Window("exercise")!;

        // START: the probe window shows both entities' velocity fields at 0
        // (reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        var pos = btn.GlobalPosition + new Vector2(1, 1);
        var ev = new InputEventMouseButton { Position = pos, GlobalPosition = pos, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left };
        runner.Scene().GetViewport().PushInput(ev);
        await runner.SimulateFrames(1);
        ev = (InputEventMouseButton)ev.Duplicate(); ev.Pressed = false;
        runner.Scene().GetViewport().PushInput(ev);

        // AFTER CLICK: the action emitted the effect but it has not fired
        // yet — the probe still shows zeros.
        AssertWindowScreenshot("probe", "probe_after_click.png");

        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velX")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velY")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velX")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velY")).IsEqual("0");
        RuntimeInterop.RunIteration(1);
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velX")).IsEqual("1");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("actor", "velY")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velX")).IsEqual("0");
        Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue("button", "velY")).IsEqual("0");

        // RESULT: the effect fired — the probe shows the actor's velX at 1
        // while the button's fields remain 0.
        await runner.SimulateFrames(2);
        AssertWindowScreenshot("probe", "probe_result.png");
    }
}