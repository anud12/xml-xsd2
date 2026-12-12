using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.StopOrder;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_clear_goal_order_it_should_halt_movement_and_freeze_the_viewport_fields() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // START: initial state of the dedicated "probe" window
        // (reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        // Move command towards (4, 0); one tick walks to (1, 0).
        await ClickWindow(scene.Window("cmd"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("4");

        // CHANGE 1: mid-walk position (1, 0) with the goal keys published.
        AssertWindowScreenshot("probe", "probe_c1.png");

        // Stop order mid-walk: clearGoal removes the goal keys...
        await ClickWindow(scene.Window("stop"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // ...and the unit never took another step: the pending schedule died
        // on its gate (active() absent), so the fields freeze at (1, 0).
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");

        // CHANGE 2 (STOP): the goal keys are gone (asserted above) and the
        // probe window shows the position frozen at (1, 0).
        AssertWindowScreenshot("probe", "probe_stopped.png");

        // Long after the stop the fields are still frozen.
        RuntimeInterop.RunIteration(20);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");

        // RESULT: still frozen at (1, 0) 20 iterations after the stop — the
        // capture matches the stopped state, proving the schedule stayed dead.
        AssertWindowScreenshot("probe", "probe_result.png");
    }

    async Task ClickWindow(Godot.Node window) {
        var control = (Control)window;
        var pos = control.GlobalPosition + new Vector2(1, 1);
        var ev = new InputEventMouseButton {
            Position = pos, GlobalPosition = pos,
            ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left
        };
        runner.Scene().GetViewport().PushInput(ev);
        await runner.SimulateFrames(1);
        ev = (InputEventMouseButton)ev.Duplicate();
        ev.Pressed = false;
        runner.Scene().GetViewport().PushInput(ev);
        await runner.SimulateFrames(1);
    }
}