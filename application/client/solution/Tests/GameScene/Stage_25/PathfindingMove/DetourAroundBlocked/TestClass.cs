using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.DetourAroundBlocked;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_blocked_cells_it_should_route_around_the_obstacle_and_show_the_detour_in_the_viewport() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // A wall of static obstacles at x=2 (y=0..3) blocks the straight line
        // from (0,0) to (4,0). The A* detour routes via the y=4 corridor:
        // (0,0) (1,1) (1,2) (1,3) (1,4) (2,4) (3,4) (4,3) (4,2) (4,1) (4,0).

        // START: initial state of the dedicated "probe" window (reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        await ClickWindow(scene.Window("cmd"));

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("1");

        // Mid-detour the goal keys already advertise the final destination.
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("4");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("0");

        // CHANGE 1: first detour step.
        AssertWindowScreenshot("probe", "probe_c1.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("2");

        // CHANGE 2.
        AssertWindowScreenshot("probe", "probe_c2.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("3");

        // CHANGE 3.
        AssertWindowScreenshot("probe", "probe_c3.png");

        // The viewport shows the unit sweeping around the wall: x stays 1
        // while y climbs to the corridor row, then x advances along y=4.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("4");

        // CHANGE 4: the corridor corner segment — the turn row of the detour.
        AssertWindowScreenshot("probe", "probe_corner.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("4");

        // CHANGE 5: along the corridor row, past the wall column.
        AssertWindowScreenshot("probe", "probe_c5.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("4");

        // CHANGE 6.
        AssertWindowScreenshot("probe", "probe_c6.png");

        // Down the east side of the wall.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("4");
        scene.AssertPanelThat("hy").HasContentText("3");

        // CHANGE 7: rounding the wall's south-east corner.
        AssertWindowScreenshot("probe", "probe_c7.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("4");
        scene.AssertPanelThat("hy").HasContentText("2");

        // CHANGE 8.
        AssertWindowScreenshot("probe", "probe_c8.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("4");
        scene.AssertPanelThat("hy").HasContentText("1");

        // CHANGE 9.
        AssertWindowScreenshot("probe", "probe_c9.png");

        // Arrival: the last tick lands exactly on the goal; the goal keys are
        // removed and the schedule is dead.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("4");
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