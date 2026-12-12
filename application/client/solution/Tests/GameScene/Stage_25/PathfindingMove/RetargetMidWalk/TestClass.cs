using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.RetargetMidWalk;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_second_set_goal_mid_walk_it_should_re_path_from_the_current_cell() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // START: initial state of the dedicated "probe" window
        // (reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        // First command: walk towards (4, 0).
        await ClickWindow(scene.Window("cmd-a"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");

        // CHANGE 1: first step towards the original goal.
        AssertWindowScreenshot("probe", "probe_c1.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("4");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("0");

        // CHANGE 2: still on the ORIGINAL trajectory towards (4, 0).
        AssertWindowScreenshot("probe", "probe_c2.png");

        // Second command MID-WALK: retarget to (2, 4). The route clears and
        // re-resolves from the CURRENT cell (2, 0) — not from the old
        // trajectory towards (4, 0).
        await ClickWindow(scene.Window("cmd-b"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("1");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("2");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("4");

        // CHANGE 3 (RETARGET): the route now descends from (2, 0) towards the
        // new goal (2, 4) instead of continuing towards (4, 0).
        AssertWindowScreenshot("probe", "probe_retarget.png");

        // Straight down the new corridor to (2, 4).
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("2");

        // CHANGE 4.
        AssertWindowScreenshot("probe", "probe_c4.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("3");

        // CHANGE 5.
        AssertWindowScreenshot("probe", "probe_c5.png");

        // Arrival at the NEW goal; the goal keys are removed.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("4");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // RESULT: parked on the NEW goal with the goal keys removed.
        AssertWindowScreenshot("probe", "probe_arrived.png");

        // The old goal (4, 0) was never reached; further iterations no-op.
        RuntimeInterop.RunIteration(10);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("4");

        // Post no-op stretch: the schedule died on arrival, so this capture is
        // the arrival state again — nothing moved during the idle iterations.
        AssertWindowScreenshot("probe", "probe_after_noop.png");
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