using Godot;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using NewGameProject.Tests.XUnit;
using NewGameProject.UI;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_33.InputBubbling;

/// <summary>
/// Stage_33 — rejected onInput presses keep bubbling.
///
/// DISCOVERED ISSUE: UiWindow.EmitInputMouseButton marked EVERY button event
/// handled via GetViewport().SetInputAsHandled() even when the JS
/// onInputWhileHovered predicates REJECTED it, stopping the native GUI walk —
/// the camera wheel zoom and the ancestor handlers never saw wheel presses
/// over the handler panels. FIXED (uncommitted working tree): the runtime
/// `runtime_ui_js_input` returns the consumed bool (application/runtime/src/
/// ffi_mod/misc/ui_state.rs) and UiWindow.Interactivity gates
/// SetInputAsHandled on it — a rejected press keeps bubbling.
///
/// Fixture (two hosts, one child shape each — the DIVISION ("ui.panel", Pass
/// mouse filter) whose onInputWhileHovered accepts RIGHT presses only):
///  - "map-host": a camera window (zoom ON, no pan/rotate flags) carrying a
///    legacy string-form ancestor spy handler ("spy-press"); the child
///    "map-panel" division fills it. The Godot walk (Viewport._gui_call_input)
///    delivers GuiInput up the ancestor chain and a STOP-filtered control
///    marks the event handled and breaks the walk — the camera clip
///    ("__cameraClip", Stop) is the camera's wheel-zoom receiver: a rejected
///    wheel press over the child bubbles THROUGH the division (un-consumed)
///    to the clip, which zooms; a rejected MIDDLE press stops at the clip
///    (Stop, non-scroll) instead.
///  - "plain-host": the same shape WITHOUT a camera clip — the rejected
///    middle press bubbles all the way to the host's own handler (the
///    ancestor spy), which the pre-fix handled-marking never let see it.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    async Task<AssertScene> Setup() {
        UiCameraOptions.ZoomSensitivity = 0.5f;
        UiCameraOptions.ZoomMin = 0.25f;
        UiCameraOptions.ZoomMax = 4f;
        ClearOutput();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/panel_fill.png", "panel_fill.png")
            // The probe's font rides the ARCHIVE: the engine's font cache is
            // static and keyed by path (UiWindow.Content.LoadFontFile), so a
            // module that references a font absent from its own archive
            // renders with the theme default font in a cold process and with
            // the leaked cached face in a warm one — the reference would be
            // context-dependent. Bundling the font pins it in every context.
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(3);
        return scene;
    }

    /// Pushes a button press (+ release a frame later) at the given global
    /// point through the scene viewport.
    async Task PushButton(Vector2 point, MouseButton button, float factor = 0) {
        var viewport = runner.Scene().GetViewport();
        var mask = button switch {
            MouseButton.Left => MouseButtonMask.Left,
            MouseButton.Right => MouseButtonMask.Right,
            MouseButton.Middle => MouseButtonMask.Middle,
            _ => (MouseButtonMask)0,
        };
        viewport.PushInput(new InputEventMouseButton {
            Position = point,
            GlobalPosition = point,
            ButtonIndex = button,
            Pressed = true,
            ButtonMask = mask,
            Factor = factor,
        });
        await runner.SimulateFrames(1);
        viewport.PushInput(new InputEventMouseButton {
            Position = point,
            GlobalPosition = point,
            ButtonIndex = button,
            Pressed = false,
            ButtonMask = 0,
            Factor = factor,
        });
        await runner.SimulateFrames(1);
    }

    /// <summary>
    /// (a)+(c) The accepted press is CONSUMED: the child's map action fires
    /// and the ancestor spy stays silent — the consumed dispatch stops the
    /// native GUI walk (the accepted right press does not double-react the
    /// ancestor handler).
    /// </summary>
    [TestCategory("Stage_33")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_accepted_right_press_over_the_child_it_should_consume_and_keep_the_ancestor_silent() {
        CleanupArchive();
        var scene = await Setup();
        var panel = scene.Window("map-panel");
        var point = panel.GetGlobalRect().GetCenter();
        SimulateMouse(point);
        await PushButton(point, MouseButton.Right);
        await runner.SimulateFrames(2);

        // The child's own action fired (the accepted press).
        AssertRuntimeOutputContains("___Stage33 map right press fired___");
        // The ancestor spy stayed silent: the consumed dispatch stopped the
        // native GUI walk (no double reaction).
        AssertRuntimeOutputContainsNot("___Stage33 spy press fired___");
        // The DECISIVE visual moment (the Stage_29 comparison flow): the
        // rendered dispatch probe shows the CONSUMED mark ("map") — the
        // accepted press stamped the child's setter and nothing else.
        // (State pin: the consumed dispatch renders identically pre-fix —
        // the (a) pre-fix evidence is the numeric spy-silence pin.)
        scene.AssertPanelThat("dispatch-probe")
            .ViewportMatches("expected/consumed/dispatch-probe.png");
        ClearSimulatedMouse();
    }

    /// <summary>
    /// (b) The REJECTED wheel press keeps bubbling: over the camera host's
    /// right-press-only child it is NOT consumed — the camera clip's wheel
    /// handler receives it and zooms (CameraScale changes). Pre-fix the
    /// division marked the wheel event handled, so the walk broke AT the
    /// division and the camera never saw it.
    /// </summary>
    [TestCategory("Stage_33")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_rejected_wheel_press_over_the_child_it_should_bubble_and_zoom_the_camera() {
        CleanupArchive();
        var scene = await Setup();
        var host = scene.Window("map-host");
        var panel = scene.Window("map-panel");
        var point = panel.GetGlobalRect().GetCenter();
        SimulateMouse(point);

        var scaleBefore = host.CameraScale;
        await PushButton(point, MouseButton.WheelDown, 1f);
        await runner.SimulateFrames(2);
        // The DECISIVE visual moment (the Stage_29 comparison flow): the
        // camera-zoomed host — the fill-painted window content is rescaled
        // by the bubbled wheel press, so the crop shows the zoom change.
        // Pre-fix the division swallowed the wheel press: no zoom, and the
        // crop mismatches the zoomed reference. Captured BEFORE the numeric
        // pin so the viewport gate fails pre-fix too.
        scene.AssertPanelThat("map-host")
            .ViewportMatches("expected/zoomed/map-host.png");
        Assertions.AssertThat(host.CameraScale < scaleBefore)
            .OverrideFailureMessage($"the camera did not zoom on the bubbled wheel press: {scaleBefore} -> {host.CameraScale}")
            .IsTrue();
        // The child's right-only action did NOT fire (the wheel was rejected).
        AssertRuntimeOutputContainsNot("___Stage33 map right press fired___");
        ClearSimulatedMouse();
    }

    /// <summary>
    /// (b) The REJECTED middle press keeps bubbling: over the camera-less
    /// host's right-press-only child it is NOT consumed — it bubbles to the
    /// host's own handler (the ancestor spy fires). Pre-fix the division
    /// marked the middle event handled, so the walk broke AT the division
    /// and the ancestor spy never saw it. (The camera host's clip is a
    /// STOP-filtered control — the Godot walk breaks there for non-scroll
    /// presses — so the ancestor-spy pin uses the camera-less host.)
    /// </summary>
    [TestCategory("Stage_33")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_rejected_middle_press_over_the_child_it_should_bubble_to_the_ancestor_handler() {
        CleanupArchive();
        var scene = await Setup();
        var panel = scene.Window("plain-panel");
        var point = panel.GetGlobalRect().GetCenter();
        SimulateMouse(point);

        await PushButton(point, MouseButton.Middle);
        await runner.SimulateFrames(2);
        // The DECISIVE visual moment (the Stage_29 comparison flow): the
        // rendered dispatch probe shows the BUBBLED mark ("spy") — the
        // rejected press reached the ancestor handler. Pre-fix the walk
        // broke AT the division: the probe stayed "none" and the crop
        // mismatches the bubbled reference. Captured BEFORE the numeric
        // pins so the viewport gate fails pre-fix too.
        scene.AssertPanelThat("dispatch-probe")
            .ViewportMatches("expected/bubbled/dispatch-probe.png");
        // The ancestor spy received the rejected middle press (the plain
        // host's spy action — "spy-plain").
        AssertRuntimeOutputContains("___Stage33 spy plain fired___");
        // The child's right-only action did NOT fire (the middle was rejected).
        AssertRuntimeOutputContainsNot("___Stage33 map right press fired___");
        ClearSimulatedMouse();
    }
}