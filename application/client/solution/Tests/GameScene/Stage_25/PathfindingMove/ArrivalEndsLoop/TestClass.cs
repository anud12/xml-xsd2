using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.ArrivalEndsLoop;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_arrival_it_should_end_the_recurring_schedule_and_ignore_further_iterations() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // START: initial state of the dedicated "probe" window
        // (reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        // Walk to (3, 0): three ticks, arrival on the third.
        await ClickWindow(scene.Window("cmd"));

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");

        // CHANGE 1: first step.
        AssertWindowScreenshot("probe", "probe_c1.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");

        // CHANGE 2: second step.
        AssertWindowScreenshot("probe", "probe_c2.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("0");
        // Arrival fired the goal-empty callback: the goal keys are removed.
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");

        // RESULT: parked on the goal with the goal keys removed.
        AssertWindowScreenshot("probe", "probe_arrived.png");

        // The schedule died on arrival: 50 further iterations change nothing.
        RuntimeInterop.RunIteration(50);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // Post no-op stretch: one capture after the 50 idle iterations proves
        // nothing changed — this reference is the arrival state again.
        AssertWindowScreenshot("probe", "probe_after_noop.png");

        // And yet more iterations: the unit stays parked at the goal (only the
        // field assertions continue; no additional capture for identical frames).
        RuntimeInterop.RunIteration(50);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("0");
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