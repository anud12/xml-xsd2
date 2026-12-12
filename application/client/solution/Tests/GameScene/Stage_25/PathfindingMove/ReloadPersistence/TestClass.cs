using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.ReloadPersistence;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_hot_reload_mid_walk_it_should_keep_goal_and_position_and_resume_movement() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // START: initial state of the dedicated "probe" window
        // (reference-generation mode on first run).
        AssertWindowScreenshot("probe", "probe_start.png");

        // Walk towards (4, 0) for two ticks: the unit stands at (2, 0) with
        // the goal keys published.
        await ClickWindow(scene.Window("cmd"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");

        // CHANGE 1: first step.
        AssertWindowScreenshot("probe", "probe_c1.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("4");

        // CHANGE 2: pre-reload mid-walk state at (2, 0).
        AssertWindowScreenshot("probe", "probe_c2.png");

        // Hot reload: the module is reinstalled WITHOUT clearing runtime
        // state. The published goal keys and position must survive, and the
        // reinstalled module must still render the viewport fields.
        ReloadCurrentArchive();
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("4");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("0");

        // RELOAD: the reinstalled module still paints the persisted position
        // (2, 0) — the reference matches probe_c2.png, proving nothing was
        // lost or reset by the reload.
        AssertWindowScreenshot("probe", "probe_reloaded.png");

        // Re-issue the same move order after the reload: setGoal idempotency
        // plus the stored route make movement resume from the CURRENT cell.
        await ClickWindow(scene.Window("cmd"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("0");

        // CHANGE 3: movement RESUMED post-reload — the probe moved off (2, 0).
        AssertWindowScreenshot("probe", "probe_c3.png");

        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("hx").HasContentText("4");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");

        // RESULT: arrival after the reload-resume, goal keys removed.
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