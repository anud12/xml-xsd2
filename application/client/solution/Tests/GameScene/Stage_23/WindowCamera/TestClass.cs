using System.Text.Json;
using Godot;
using NewGameProject.Tests.XUnit;
using NewGameProject.UI;
using GdUnit4.Examples.Basics.Setup.Sources.UI;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_23.WindowCamera;

[TestSuite]
public partial class TestClass : Steps
{
    async Task<AssertScene> Setup()
    {
        UiCameraOptions.PanMode = "grabMap"; UiCameraOptions.PanSpeed = 220;
        UiCameraOptions.SteerDeadZone = 10; UiCameraOptions.SteerFullRange = 60;
        UiCameraOptions.ZoomSensitivity = 0.5f; UiCameraOptions.ZoomMin = 0.25f; UiCameraOptions.ZoomMax = 4f;
        UiCameraOptions.EdgePanEnabled = false; UiCameraOptions.EdgePanSpeed = 240; UiCameraOptions.EdgePanBand = 12;
        UiCameraOptions.RotateBinding = "Right";
        UiCameraOptions.PanKeyLeft = "Left"; UiCameraOptions.PanKeyRight = "Right";
        UiCameraOptions.PanKeyUp = "Up"; UiCameraOptions.PanKeyDown = "Down";
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/border.png", "border.png").AddFileToArchive("module/title-tex.png", "title-tex.png")
            .AddFileToArchive("module/bg-checker.png", "bg-checker.png")
            .AddFileToArchive("module/bg-stripes.png", "bg-stripes.png")
            .EnsureDllAccessible().ProcessArchive();
        SimulateMouse(Vector2.Zero);
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        return scene;
    }

    static JsonElement CameraOptions(string id)
    {
        var options = UiStateReader.GetOptions(id);
        if (options is null || !options.Value.TryGetProperty("camera", out var camera)) return default;
        return camera;
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_camera_declaration_combinations_they_and_limit_zero_should_round_trip()
    {
        CleanupArchive();
        var scene = await Setup();
        await AssertPanelThat(scene.Root.FindWindowById("camera-omitted")!).AssertRenderMatches("declaration_omitted.png");
        await AssertPanelThat(scene.Root.FindWindowById("camera-empty")!).AssertRenderMatches("declaration_empty.png");
        await AssertPanelThat(scene.Root.FindWindowById("camera-pan")!).AssertRenderMatches("declaration_pan.png");
        await AssertPanelThat(scene.Root.FindWindowById("camera-combined")!).AssertRenderMatches("declaration_combined.png");
        await AssertPanelThat(scene.Root.FindWindowById("camera-center")!).AssertRenderMatches("declaration_center.png");
        var omitted = UiStateReader.GetOptions("camera-omitted");
        Assertions.AssertThat(omitted.HasValue && omitted.Value.TryGetProperty("camera", out _)).IsFalse();
        Assertions.AssertThat(CameraOptions("camera-empty").ValueKind).IsEqual(JsonValueKind.Undefined);
        Assertions.AssertThat(CameraOptions("camera-pan").GetProperty("pan").GetBoolean()).IsTrue();
        var combined = CameraOptions("camera-combined");
        Assertions.AssertThat(combined.GetProperty("zoom").GetString()).IsEqual("pointerAnchor");
        Assertions.AssertThat(combined.GetProperty("limit").GetProperty("offset").GetDouble()).IsEqual(0.0);
        Assertions.AssertThat(CameraOptions("camera-center").GetProperty("zoom").GetString()).IsEqual("viewportCenterAnchor");
        Assertions.AssertThat(sceneRootCameraActive("camera-pan")).IsTrue();
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_camera_it_should_add_a_transform_layer_without_changing_the_one_to_one_layout()
    {
        CleanupArchive();
        var scene = await Setup();
        var plain = scene.Root.FindWindowById("camera-plain");
        await AssertPanelThat(plain!).AssertRenderMatches("transform_plain.png");
        var camera = scene.Root.FindWindowById("camera-pan");
        await AssertPanelThat(camera!).AssertRenderMatches("transform_camera.png");
        Assertions.AssertThat(plain != null && camera != null).IsTrue();
        Assertions.AssertThat(camera!.CameraClip != null).IsTrue();
        Assertions.AssertThat(camera.CameraContent != null).IsTrue();
        Assertions.AssertThat(camera.CameraScale).IsEqual(1f);
        Assertions.AssertThat(camera.CameraPan).IsEqual(Vector2.Zero);
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_camera_window_it_should_preserve_the_one_to_one_child_layout()
    {
        CleanupArchive();
        var scene = await Setup();
        var cam = scene.Root.FindWindowById("camera-layout")!; var plain = scene.Root.FindWindowById("plain-layout")!;
        await AssertPanelThat(cam).AssertRenderMatches("layout_camera.png");
        await AssertPanelThat(plain).AssertRenderMatches("layout_plain.png");
        var cameraChild = scene.Root.FindWindowById("camera-child");
        var plainChild = scene.Root.FindWindowById("plain-child");
        Assertions.AssertThat(cameraChild != null && plainChild != null).IsTrue();
                var cameraRect = cameraChild!.GetGlobalRect(); var plainRect = plainChild!.GetGlobalRect();
        Assertions.AssertThat(cameraRect.Position - cam.GetGlobalRect().Position).IsEqual(plainRect.Position - plain.GetGlobalRect().Position);
        Assertions.AssertThat(cameraRect.Size).IsEqual(plainRect.Size);
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_camera_window_its_title_drag_should_still_move_the_window()
    {
        CleanupArchive();
        var scene = await Setup();
        var window = scene.Root.FindWindowById("camera-title")!; await AssertPanelThat(window).AssertRenderMatches("title_before.png"); var before = window.GlobalPosition;
        var start = before + new Vector2(30, 10); var delta = new Vector2(25, 18); var viewport = runner.Scene().GetViewport();
        viewport.PushInput(new InputEventMouseButton { Position = start, GlobalPosition = start, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left });
        viewport.PushInput(new InputEventMouseMotion { Position = start + delta, GlobalPosition = start + delta, Relative = delta });
        viewport.PushInput(new InputEventMouseButton { Position = start + delta, GlobalPosition = start + delta, ButtonIndex = MouseButton.Left, Pressed = false });
        await runner.SimulateFrames(3);
        await AssertPanelThat(window).AssertRenderMatches("title_after_drag.png");
        Assertions.AssertThat(window.GlobalPosition).IsEqual(before + delta);
        Assertions.AssertThat(window.CameraPan).IsEqual(Vector2.Zero);
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_camera_window_it_should_still_position_by_screen_anchoring()
    {
        CleanupArchive();
        var scene = await Setup();
        var camera = scene.Root.FindWindowById("camera-anchor")!; var plain = scene.Root.FindWindowById("plain-anchor")!;
        await AssertPanelThat(camera).AssertRenderMatches("anchor_camera.png");
        await AssertPanelThat(plain).AssertRenderMatches("anchor_plain.png");
        Assertions.AssertThat(camera.GlobalPosition).IsEqual(plain.GlobalPosition);
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_camera_window_resize_should_still_work()
    {
        CleanupArchive();
        var scene = await Setup();
        var window = scene.Root.FindWindowById("camera-resize")!; await AssertPanelThat(window).AssertRenderMatches("resize_initial.png"); var before = window.Size; var clip = window.CameraClip!;
        Assertions.AssertThat(window.CameraActive).IsTrue();
        var viewport = runner.Scene().GetViewport();
        await DragGrip("__resizeGripRight", new Vector2(35, 0));
        Assertions.AssertThat(window.Size.X).IsEqual(before.X + 35);
        Assertions.AssertThat(window.Size.Y).IsEqual(before.Y);
        await AssertPanelThat(window).AssertRenderMatches("resize_after_right.png");
        // 155 − 2×3 border = inner content rect.
        Assertions.AssertThat(clip.Size.X).IsEqual(window.Size.X - 6);
        Assertions.AssertThat(float.IsFinite(window.CameraScale) && window.CameraScale > 0).IsTrue();
        await DragGrip("__resizeGripBottom", new Vector2(0, 25));
        Assertions.AssertThat(window.Size.X).IsEqual(before.X + 35);
        Assertions.AssertThat(window.Size.Y).IsEqual(before.Y + 25);
        await AssertPanelThat(window).AssertRenderMatches("resize_after_bottom.png");
        Assertions.AssertThat(clip.Size).IsEqual(window.Size - new Vector2(6, 6));
        Assertions.AssertThat(float.IsFinite(window.CameraScale) && window.CameraScale > 0).IsTrue();

        async Task DragGrip(string name, Vector2 delta)
        {
            var point = window.GetNode<Control>(name).GetGlobalRect().GetCenter();
            viewport.PushInput(new InputEventMouseButton { Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left });
            viewport.PushInput(new InputEventMouseMotion { Position = point + delta, GlobalPosition = point + delta, Relative = delta, ButtonMask = MouseButtonMask.Left });
            viewport.PushInput(new InputEventMouseButton { Position = point + delta, GlobalPosition = point + delta, ButtonIndex = MouseButton.Left, Pressed = false });
            await runner.SimulateFrames(3);
        }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_grab_pan_it_should_follow_the_pointer_and_stop()
    {
        CleanupArchive();
        var oldMode = UiCameraOptions.PanMode;
        try
        {
            var scene = await Setup();
            UiCameraOptions.PanMode = "grabMap";
            var window = scene.Root.FindWindowById("camera-grab")!;
            await AssertPanelThat(window).AssertRenderMatches("grab_initial.png");
            var viewport = runner.Scene().GetViewport(); var point = window.CameraClip!.GetGlobalRect().GetCenter(); SimulateMouse(point);
            viewport.PushInput(new InputEventMouseButton { Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            var moved = point + new Vector2(30, 0);
            viewport.PushInput(new InputEventMouseMotion { Position = moved, GlobalPosition = moved, Relative = moved - point, ButtonMask = MouseButtonMask.Middle });
            await runner.SimulateFrames(1);
            Assertions.AssertThat(Mathf.Abs(window.CameraPan.X - 30) < 1).IsTrue();
            viewport.PushInput(new InputEventMouseButton { Position = moved, GlobalPosition = moved, ButtonIndex = MouseButton.Middle, Pressed = false });
            await runner.SimulateFrames(1);
            var stopped = window.CameraPan;
            await AssertPanelThat(window).AssertRenderMatches("grab_after_release.png");
            viewport.PushInput(new InputEventMouseButton { Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            viewport.PushInput(new InputEventMouseMotion { Position = moved, GlobalPosition = moved, Relative = moved - point, ButtonMask = MouseButtonMask.Middle });
            await runner.SimulateFrames(1);
            viewport.PushInput(new InputEventMouseButton { Position = moved, GlobalPosition = moved, ButtonIndex = MouseButton.Middle, Pressed = false });
            await runner.SimulateFrames(1);
            await AssertPanelThat(window).AssertRenderMatches("grab_after_second.png");
            Assertions.AssertThat(Mathf.Abs(window.CameraPan.X - 60) < 1).IsTrue();
            var beforeHold = window.CameraPan; await runner.SimulateFrames(5);
            await AssertPanelThat(window).AssertRenderMatches("grab_stopped.png");
            Assertions.AssertThat(window.CameraPan).IsEqual(beforeHold);
            Assertions.AssertThat(Mathf.Abs(stopped.X - 30) < 1).IsTrue();
        }
        finally { UiCameraOptions.PanMode = oldMode; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_middle_button_over_an_inner_panel_it_should_pan()
    {
        CleanupArchive();
        var oldMode = UiCameraOptions.PanMode;
        try
        {
            UiCameraOptions.PanMode = "grabMap";
            var scene = await Setup();
            var window = scene.Root.FindWindowById("camera-grab")!;
            var inner = scene.Root.FindWindowById("camera-grab-content")!;
            var viewport = runner.Scene().GetViewport();
            var point = inner.GetGlobalRect().GetCenter();
            SimulateMouse(point);
            viewport.PushInput(new InputEventMouseButton { Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            var moved = point + new Vector2(20, 0);
            viewport.PushInput(new InputEventMouseMotion { Position = moved, GlobalPosition = moved, Relative = new Vector2(20, 0), ButtonMask = MouseButtonMask.Middle });
            await runner.SimulateFrames(1);
            Assertions.AssertThat(Mathf.Abs(window.CameraPan.X - 20) < 1).IsTrue();
            viewport.PushInput(new InputEventMouseButton { Position = moved, GlobalPosition = moved, ButtonIndex = MouseButton.Middle, Pressed = false });
            await runner.SimulateFrames(1);
            var held = window.CameraPan;
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(held);
            viewport.PushInput(new InputEventMouseButton { Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left });
            viewport.PushInput(new InputEventMouseMotion { Position = moved, GlobalPosition = moved, Relative = new Vector2(20, 0), ButtonMask = MouseButtonMask.Left });
            viewport.PushInput(new InputEventMouseButton { Position = moved, GlobalPosition = moved, ButtonIndex = MouseButton.Left, Pressed = false });
            await runner.SimulateFrames(3);
            Assertions.AssertThat(window.CameraPan).IsEqual(held);
            ClearSimulatedMouse();
        }
        finally { UiCameraOptions.PanMode = oldMode; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_steer_pan_it_should_move_at_a_constant_rate()
    {
        CleanupArchive();
        var oldMode = UiCameraOptions.PanMode; var oldDead = UiCameraOptions.SteerDeadZone; var oldRange = UiCameraOptions.SteerFullRange; var oldSpeed = UiCameraOptions.PanSpeed;
        try
        {
            var scene = await Setup();
            UiCameraOptions.PanMode = "steerCamera"; UiCameraOptions.SteerDeadZone = 5; UiCameraOptions.SteerFullRange = 45; UiCameraOptions.PanSpeed = 100;
            var window = scene.Root.FindWindowById("camera-steer")!; await AssertPanelThat(window).AssertRenderMatches("steer_initial.png"); var viewport = runner.Scene().GetViewport(); var p = window.CameraClip!.GetGlobalRect().GetCenter(); var q = p + new Vector2(20, 0); SimulateMouse(p);
            viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            viewport.PushInput(new InputEventMouseMotion { Position = q, GlobalPosition = q, Relative = q - p, ButtonMask = MouseButtonMask.Middle });
            SimulateMouse(q);
            // Frame deltas are real-time in the headless runner, so the
            // assertions use timing-tolerant bounds instead of an exact
            // per-frame ratio (and the mid-gesture render is not snapshotted).
            await runner.SimulateFrames(2); var first = window.CameraPan.X;
            await runner.SimulateFrames(4); var total = window.CameraPan.X; var additional = total - first;
            var speed = UiCameraOptions.PanSpeed * ((20 - UiCameraOptions.SteerDeadZone) / (UiCameraOptions.SteerFullRange - UiCameraOptions.SteerDeadZone));
            Assertions.AssertThat(first > 0 && additional > 0).IsTrue();
            Assertions.AssertThat(additional / first > .5f && additional / first < 2f).IsTrue();
            Assertions.AssertThat(total > 0 && total <= speed * .5f + .1f).IsTrue();
            viewport.PushInput(new InputEventMouseButton { Position = q, GlobalPosition = q, ButtonIndex = MouseButton.Middle, Pressed = false });
        }
        finally { UiCameraOptions.PanMode = oldMode; UiCameraOptions.SteerDeadZone = oldDead; UiCameraOptions.SteerFullRange = oldRange; UiCameraOptions.PanSpeed = oldSpeed; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_steer_pan_in_the_dead_zone_it_should_stay_still()
    {
        CleanupArchive();
        var oldMode = UiCameraOptions.PanMode; var oldDead = UiCameraOptions.SteerDeadZone;
        try
        {
            var scene = await Setup();
            UiCameraOptions.PanMode = "steerCamera"; UiCameraOptions.SteerDeadZone = 12;
            var window = scene.Root.FindWindowById("camera-dead-zone")!; await AssertPanelThat(window).AssertRenderMatches("dead_zone_initial.png"); var viewport = runner.Scene().GetViewport(); var p = window.CameraClip!.GetGlobalRect().GetCenter(); var q = p + new Vector2(8, 0); SimulateMouse(p);
            viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            viewport.PushInput(new InputEventMouseMotion { Position = q, GlobalPosition = q, Relative = q - p, ButtonMask = MouseButtonMask.Middle });
            SimulateMouse(q);
            await runner.SimulateFrames(5); await AssertPanelThat(window).AssertRenderMatches("dead_zone_after_motion.png");
            Assertions.AssertThat(window.CameraPan).IsEqual(Vector2.Zero);
            viewport.PushInput(new InputEventMouseButton { Position = q, GlobalPosition = q, ButtonIndex = MouseButton.Middle, Pressed = false });
        }
        finally { UiCameraOptions.PanMode = oldMode; UiCameraOptions.SteerDeadZone = oldDead; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_released_steer_pan_it_should_stop()
    {
        CleanupArchive();
        var oldMode = UiCameraOptions.PanMode; var oldDead = UiCameraOptions.SteerDeadZone;
        try
        {
            var scene = await Setup();
            UiCameraOptions.PanMode = "steerCamera"; UiCameraOptions.SteerDeadZone = 5;
            var window = scene.Root.FindWindowById("camera-release")!; await AssertPanelThat(window).AssertRenderMatches("release_initial.png"); var viewport = runner.Scene().GetViewport(); var p = window.CameraClip!.GetGlobalRect().GetCenter(); var q = p + new Vector2(25, 0); SimulateMouse(p);
            viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            viewport.PushInput(new InputEventMouseMotion { Position = q, GlobalPosition = q, Relative = q - p, ButtonMask = MouseButtonMask.Middle });
            SimulateMouse(q);
            // The pan position after a steer gesture is timing-dependent
            // (real-time frame deltas), so assert the number, not pixels.
            await runner.SimulateFrames(4); Assertions.AssertThat(window.CameraPan.X > 0).IsTrue();
            viewport.PushInput(new InputEventMouseButton { Position = q, GlobalPosition = q, ButtonIndex = MouseButton.Middle, Pressed = false });
            SimulateMouse(p);
            var released = window.CameraPan; await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(released);
        }
        finally { UiCameraOptions.PanMode = oldMode; UiCameraOptions.SteerDeadZone = oldDead; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_pointer_at_the_window_edge_it_should_pan()
    {
        CleanupArchive();
        var oldEnabled = UiCameraOptions.EdgePanEnabled;
        try
        {
            var scene = await Setup();
            UiCameraOptions.EdgePanEnabled = true;
            var window = scene.Root.FindWindowById("camera-edge")!;
            await AssertPanelThat(window).AssertRenderMatches("edge_initial.png");
            var rect = window.GetGlobalRect();
            var pt = new Vector2(rect.End.X - UiCameraOptions.EdgePanBand / 2f, rect.GetCenter().Y);
            SimulateMouse(pt);
            await runner.SimulateFrames(5);
            var pan = window.CameraPan;
            Assertions.AssertThat(pan.X < 0).IsTrue();
            Assertions.AssertThat(float.IsFinite(pan.X)).IsTrue();
            Assertions.AssertThat(pan.X > -UiCameraOptions.EdgePanSpeed * 1.5f).IsTrue();
            var held = window.CameraPan;
            SimulateMouse(rect.GetCenter());
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(held);
        }
        finally { ClearSimulatedMouse(); UiCameraOptions.EdgePanEnabled = oldEnabled; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_the_top_edge_band_it_should_start_below_the_title()
    {
        CleanupArchive();
        var oldEnabled = UiCameraOptions.EdgePanEnabled;
        try
        {
            var scene = await Setup();
            UiCameraOptions.EdgePanEnabled = true;
            var window = scene.Root.FindWindowById("camera-edge")!;
            var rect = window.GetGlobalRect();
            SimulateMouse(new Vector2(rect.GetCenter().X, rect.Position.Y + 5f));
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(Vector2.Zero);

            SimulateMouse(new Vector2(rect.GetCenter().X, rect.Position.Y + 20f + UiCameraOptions.EdgePanBand / 2f));
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan.Y > 0).IsTrue();
            Assertions.AssertThat(float.IsFinite(window.CameraPan.Y)).IsTrue();
            Assertions.AssertThat(window.CameraPan.Y < UiCameraOptions.EdgePanSpeed * 1.5f).IsTrue();

            var held = window.CameraPan;
            SimulateMouse(rect.GetCenter());
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(held);
        }
        finally { ClearSimulatedMouse(); UiCameraOptions.EdgePanEnabled = oldEnabled; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_pointer_not_near_the_window_edge_it_should_stay_inert()
    {
        CleanupArchive();
        var oldEnabled = UiCameraOptions.EdgePanEnabled;
        try
        {
            var scene = await Setup();
            UiCameraOptions.EdgePanEnabled = true;
            var window = scene.Root.FindWindowById("camera-edge")!;
            SimulateMouse(window.GetGlobalRect().GetCenter());
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(Vector2.Zero);
        }
        finally { ClearSimulatedMouse(); UiCameraOptions.EdgePanEnabled = oldEnabled; }
    }

    [TestCategory("Stage_23")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_the_player_pref_it_should_respect_the_edge_pan_setting()
    {
        CleanupArchive();
        var oldEnabled = UiCameraOptions.EdgePanEnabled;
        try
        {
            var scene = await Setup();
            UiCameraOptions.EdgePanEnabled = false;
            var window = scene.Root.FindWindowById("camera-edge")!;
            var rect = window.GetGlobalRect();
            SimulateMouse(new Vector2(rect.End.X - UiCameraOptions.EdgePanBand / 2f, rect.GetCenter().Y));
            await runner.SimulateFrames(5);
            Assertions.AssertThat(window.CameraPan).IsEqual(Vector2.Zero);
        }
        finally { ClearSimulatedMouse(); UiCameraOptions.EdgePanEnabled = oldEnabled; }
    }

    static bool sceneRootCameraActive(string id) => UiStateReader.GetOptions(id)?.TryGetProperty("camera", out _) == true;
}
