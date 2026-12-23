using Godot;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_26.EntityPanelPosition;

[TestSuite]
public partial class TestClass : Steps
{
    async Task<AssertScene> Setup()
    {
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json").AddFileToArchive("module/title-tex.png", "title-tex.png").AddFileToArchive("module/grid_bg.png", "grid_bg.png")
            .EnsureDllAccessible().ProcessArchive();
        SimulateMouse(Vector2.Zero);
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        return scene;
    }

    void Click(Vector2 p)
    {
        var viewport = runner.Scene().GetViewport();
        viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left });
        viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Left, Pressed = false });
    }

    [TestCategory("Stage_26")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_static_expression_position_it_should_resolve_and_stick()
    {
        CleanupArchive();
        var scene = await Setup();
        var window = scene.Window("static");
        await runner.SimulateFrames(10);
        Assertions.AssertThat(window.GlobalPosition == new Vector2(300, 300)).IsTrue();
        AssertWindowScreenshot("static", "window_static_start.png");
        AssertScreenshot("view_static.png");
        await runner.SimulateFrames(10);
        Assertions.AssertThat(window.GlobalPosition == new Vector2(300, 300)).IsTrue();
        AssertWindowScreenshot("static", "window_static_after.png");
    }

    [TestCategory("Stage_26")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_window_bound_to_an_entity_number_it_should_track_it_across_ticks()
    {
        CleanupArchive();
        try
        {
            var scene = await Setup();
            var window = scene.Window("bound");
            Assertions.AssertThat(window.GlobalPosition == new Vector2(10, 20)).IsTrue();
            AssertWindowScreenshot("bound", "window_track_start.png");
            AssertScreenshot("view_track_start.png");
            Click(scene.Window("bump").GlobalPosition + new Vector2(5, 5));
            NewGameProject.Runtime.RuntimeInterop.RunIteration();
            await runner.SimulateFrames(10);
            Assertions.AssertThat(window.GlobalPosition == new Vector2(25, 20)).IsTrue();
            AssertWindowScreenshot("bound", "window_track_after_bump.png");
            AssertScreenshot("view_track_after_bump.png");
            Click(scene.Window("bump").GlobalPosition + new Vector2(5, 5));
            NewGameProject.Runtime.RuntimeInterop.RunIteration();
            await runner.SimulateFrames(10);
            Assertions.AssertThat(window.GlobalPosition == new Vector2(40, 20)).IsTrue();
            AssertWindowScreenshot("bound", "window_track_after_bump2.png");
            AssertScreenshot("view_track_after_bump2.png");
        }
        finally { ClearSimulatedMouse(); }
    }

    [TestCategory("Stage_26")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_throwing_expression_it_should_fall_back_to_the_default_geometry()
    {
        CleanupArchive();
        var scene = await Setup();
        var window = scene.Window("throwing");
        await runner.SimulateFrames(10);
        // The x expression throws: the axis is dropped and the window keeps
        // the default geometry (viewport origin). The y expression selects a
        // missing field: the .orElse default (9) applies.
        Assertions.AssertThat(window.GlobalPosition == new Vector2(0, 9)).IsTrue();
        AssertWindowScreenshot("throwing", "window_throw_fallback.png");
        AssertScreenshot("view_throw_fallback.png");
    }

    [TestCategory("Stage_26")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_drag_override_it_should_win_over_the_entity_position()
    {
        CleanupArchive();
        try
        {
            var scene = await Setup();
            var window = scene.Window("bound");
            var before = window.GlobalPosition;
            AssertWindowScreenshot("bound", "window_drag_before.png");
            AssertScreenshot("view_drag_before.png");
            // Press inside the bound window's title strip but clear of the
            // "throwing" window, which defaults to (0,9)-size 40x30 and would
            // otherwise swallow the press (it is declared after "bound").
            var p = before + new Vector2(35, 10);
            var q = p + new Vector2(35, 25);
            var viewport = runner.Scene().GetViewport();
            viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left });
            viewport.PushInput(new InputEventMouseMotion { Position = q, GlobalPosition = q, Relative = q - p });
            viewport.PushInput(new InputEventMouseButton { Position = q, GlobalPosition = q, ButtonIndex = MouseButton.Left, Pressed = false });
            await runner.SimulateFrames(3);
            var moved = window.GlobalPosition;
            GD.Print($"DBG before={before} moved={moved} pos={window.Position} gpos={window.GlobalPosition} titleBar={window.GetNodeOrNull("__titleBar")}");
            Assertions.AssertThat(moved != before).IsTrue();
            AssertWindowScreenshot("bound", "window_drag_moved.png");
            AssertScreenshot("view_drag_moved.png");
            // The entity moves, but the user drag keeps winning.
            Click(scene.Window("bump").GlobalPosition + new Vector2(5, 5));
            NewGameProject.Runtime.RuntimeInterop.RunIteration();
            await runner.SimulateFrames(10);
            Assertions.AssertThat(window.GlobalPosition == moved).IsTrue();
            AssertWindowScreenshot("bound", "window_drag_after_entity_change.png");
            AssertScreenshot("view_drag_after_entity_change.png");
        }
        finally { ClearSimulatedMouse(); }
    }

    [TestCategory("Stage_26")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_division_panel_bound_to_an_entity_number_it_should_track_it_across_ticks()
    {
        CleanupArchive();
        try
        {
            var scene = await Setup();
            var panel = scene.Window("bound-panel");
            // The division sits at local (50, 70) inside the host window at
            // (400, 300).
            Assertions.AssertThat(panel.GlobalPosition == new Vector2(450, 370)).IsTrue();
            AssertWindowScreenshot("bound-panel", "panel_track_start.png");
            AssertScreenshot("view_panel_track_start.png");
            Click(scene.Window("bump-panel").GlobalPosition + new Vector2(5, 5));
            NewGameProject.Runtime.RuntimeInterop.RunIteration();
            await runner.SimulateFrames(10);
            Assertions.AssertThat(panel.GlobalPosition == new Vector2(465, 370)).IsTrue();
            AssertWindowScreenshot("bound-panel", "panel_track_after_bump.png");
            AssertScreenshot("view_panel_track_after_bump.png");
            Click(scene.Window("bump-panel").GlobalPosition + new Vector2(5, 5));
            NewGameProject.Runtime.RuntimeInterop.RunIteration();
            await runner.SimulateFrames(10);
            Assertions.AssertThat(panel.GlobalPosition == new Vector2(480, 370)).IsTrue();
            AssertWindowScreenshot("bound-panel", "panel_track_after_bump2.png");
            AssertScreenshot("view_panel_track_after_bump2.png");
        }
        finally { ClearSimulatedMouse(); }
    }
}
