using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.SetGoalAndWalk;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_move_command_it_should_walk_the_unit_and_publish_position_to_the_viewport() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // Initial viewport: the unit sits at (0, 0) and no goal is published.
        scene.AssertPanelThat("hx").HasContentText("0");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // START: initial state of the dedicated "probe" window (its patterned
        // 0.5-alpha background + bound fields prove the move state in the
        // capture; reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        // Click the move command: the action emits move-entity for unit-1
        // with goal (3, 0) on a 10x10 grid; A* resolves a straight line.
        await ClickWindow(scene.Window("cmd"));

        // Tick 1: lazy A* resolve + one step => (1, 0); goal keys published.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("3");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("0");

        // CHANGE 1: first step visible in the probe window.
        AssertWindowScreenshot("probe", "probe_c1.png");

        // Tick 2: (2, 0) — the field advances with every iteration.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("0");

        // CHANGE 2: second step.
        AssertWindowScreenshot("probe", "probe_c2.png");

        // Tick 3: (3, 0) — arrival clears the route; the goal keys are
        // removed by the state.goal empty fire.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // RESULT: parked on the goal with the goal keys removed.
        AssertWindowScreenshot("probe", "probe_arrived.png");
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