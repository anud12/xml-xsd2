using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.MultiUnit;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_two_units_commanded_separately_both_should_move_on_independent_schedules() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // Initial viewport: unit-1 at (0,0), unit-2 at (0,4).
        scene.AssertPanelThat("hx1").HasContentText("0");
        scene.AssertPanelThat("hy1").HasContentText("0");
        scene.AssertPanelThat("hx2").HasContentText("0");
        scene.AssertPanelThat("hy2").HasContentText("4");

        // START: initial state of the dedicated "probe" window, which carries
        // BOTH units' positions (reference-generation on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        // Command unit-1 towards (3, 0).
        await ClickWindow(scene.Window("cmd1"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx1").HasContentText("1");
        scene.AssertPanelThat("hy1").HasContentText("0");
        // unit-2 is untouched by the first command.
        scene.AssertPanelThat("hx2").HasContentText("0");
        scene.AssertPanelThat("hy2").HasContentText("4");

        // CHANGE 1: only unit-1 moved; unit-2's schedule is not yet alive.
        AssertWindowScreenshot("probe", "probe_c1.png");

        // Command unit-2 towards (4, 4). The next iteration must move BOTH
        // units: two live schedule entries with per-payload (unit, goal).
        await ClickWindow(scene.Window("cmd2"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx1").HasContentText("2");
        scene.AssertPanelThat("hy1").HasContentText("0");
        scene.AssertPanelThat("hx2").HasContentText("1");
        scene.AssertPanelThat("hy2").HasContentText("4");

        // CHANGE 2: both schedules live — both units moved in one iteration.
        AssertWindowScreenshot("probe", "probe_both.png");

        // unit-1 arrives at (3, 0) while unit-2 keeps walking to (2, 4).
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx1").HasContentText("3");
        scene.AssertPanelThat("hy1").HasContentText("0");
        scene.AssertPanelThat("hx2").HasContentText("2");
        scene.AssertPanelThat("hy2").HasContentText("4");

        // CHANGE 3: unit-1's schedule died on arrival, unit-2's still alive.
        AssertWindowScreenshot("probe", "probe_arrived1.png");

        // unit-1's schedule is dead (arrival), unit-2's still alive.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx1").HasContentText("3");
        scene.AssertPanelThat("hy1").HasContentText("0");
        scene.AssertPanelThat("hx2").HasContentText("3");
        scene.AssertPanelThat("hy2").HasContentText("4");

        // CHANGE 4: unit-1 frozen at its goal, unit-2 one step closer.
        AssertWindowScreenshot("probe", "probe_c4.png");

        // unit-2 arrives at (4, 4); both goal key pairs are removed.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx1").HasContentText("3");
        scene.AssertPanelThat("hy1").HasContentText("0");
        scene.AssertPanelThat("hx2").HasContentText("4");
        scene.AssertPanelThat("hy2").HasContentText("4");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-2", "moveGoalY")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-2", "moveGoalX")).IsEqual("");

        // RESULT: both units parked on their goals, goal keys removed.
        AssertWindowScreenshot("probe", "probe_arrived.png");

        // Further iterations change nothing for either unit.
        RuntimeInterop.RunIteration(10);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx1").HasContentText("3");
        scene.AssertPanelThat("hy1").HasContentText("0");
        scene.AssertPanelThat("hx2").HasContentText("4");
        scene.AssertPanelThat("hy2").HasContentText("4");

        // Post no-op stretch: both schedules dead, so this capture is the
        // arrival state again — nothing moved during the 10 idle iterations.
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