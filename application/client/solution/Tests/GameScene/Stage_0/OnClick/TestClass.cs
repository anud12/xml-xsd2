using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_0.OnClick;

[TestSuite]
public class TestClass : Steps {
    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_routed_clicks_it_should_see_their_action_logs_in_the_runtime_output() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var parent = scene.Window("parent");
            Assertions.AssertBool(parent.MouseFilter == Control.MouseFilterEnum.Stop)
                .OverrideFailureMessage("Window with onInputWhileHovered must have MouseFilter Stop")
                .IsTrue();

            Click(parent.GlobalPosition + new Vector2(1, 1));
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");
            AssertRuntimeOutputContainsNot("___From module childAction fired line___");

            var child = scene.Window("child");
            Click(child.GlobalPosition + new Vector2(1, 1));
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module childAction fired line___");

        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_action_that_never_fired_it_should_be_absent_from_the_runtime_output() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            // No clicks have been issued, so no action log lines exist yet.
            bool threw = false;
            try {
                AssertRuntimeOutputContains("___From module stageAction fired line___");
            }
            catch (Exception) {
                threw = true;
            }
            Assertions.AssertThat(threw)
                .OverrideFailureMessage(
                    "AssertRuntimeOutputContains should have failed for an action that never fired")
                .IsTrue();

            // Conversely, asserting a line that does not exist must pass.
            AssertRuntimeOutputContainsNot("___From module stageAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_keypress_while_hovering_a_window_it_should_fire_the_handler() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var keypad = scene.Window("keypad");
            SimulateMouse(keypad.GlobalPosition + new Vector2(5, 5));
            await runner.SimulateFrames(1);

            // The key press arrives through the engine's unhandled-key path and
            // is routed to the top-most input window under the mouse.
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");
            ClearSimulatedMouse();
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_right_click_on_a_window_it_should_fire_the_handler() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var keypad = scene.Window("keypad");
            var at = keypad.GlobalPosition + new Vector2(5, 5);
            runner.Scene().GetViewport().PushInput(new InputEventMouseButton {
                Position = at,
                GlobalPosition = at,
                ButtonIndex = MouseButton.Right,
                Pressed = true,
                ButtonMask = MouseButtonMask.Right
            });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_mouse_motion_over_a_window_it_should_fire_the_handler() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var keypad = scene.Window("keypad");
            Move(runner.Scene().GetViewport(), keypad.GlobalPosition + new Vector2(5, 5));
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_onInput_short_form_combination_it_should_fire_the_action_on_a_mouse_press() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            // The parent window's handler uses the short combination form:
            // a predicates array plus execute(); the press lands on the parent
            // itself (away from the child/keypad regions) and fires the action.
            var parent = scene.Window("parent");
            Click(parent.GlobalPosition + new Vector2(1, 1));
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");
            AssertRuntimeOutputContainsNot("___From module childAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_bare_kind_view_predicate_it_should_fire_on_motion_but_not_on_a_press() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // The bare kind view i.type.isMouseMotion() is the kind-match
            // condition itself: motion reacts, a press does not.
            var motionWin = scene.Window("motionWin");
            var at = motionWin.GlobalPosition + new Vector2(5, 5);

            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module motionAction fired line___");

            ClearOutput();
            Click(at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module motionAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_conjoined_pressed_condition_it_should_fire_on_press_and_not_on_release() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var pressWin = scene.Window("pressWin");
            var at = pressWin.GlobalPosition + new Vector2(5, 5);

            // The press of a click satisfies the `pressed` conjunct.
            var press = new InputEventMouseButton {
                Position = at,
                GlobalPosition = at,
                ButtonIndex = MouseButton.Left,
                Pressed = true,
                ButtonMask = MouseButtonMask.Left
            };
            viewport.PushInput(press);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module pressAction fired line___");

            // The release of the same click does not fire a second time.
            ClearOutput();
            var release = (InputEventMouseButton)press.Duplicate();
            release.Pressed = false;
            viewport.PushInput(release);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module pressAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_key_view_assertion_it_should_fire_only_for_the_matching_key() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var keyWin = scene.Window("keyWin");
            SimulateMouse(keyWin.GlobalPosition + new Vector2(5, 5));
            await runner.SimulateFrames(1);

            // Key.A satisfies the `key.isContainingExactly(string.of("A"))` assertion.
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module keyAction fired line___");

            // Key.B does not.
            ClearOutput();
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.B, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module keyAction fired line___");
            ClearSimulatedMouse();
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_button_identity_predicate_it_should_discriminate_left_from_right() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var buttonWin = scene.Window("buttonWin");
            var at = buttonWin.GlobalPosition + new Vector2(5, 5);

            // A left click fires the left-action only.
            Click(at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module leftAction fired line___");
            AssertRuntimeOutputContainsNot("___From module rightAction fired line___");

            // A right click fires the right-action only.
            ClearOutput();
            viewport.PushInput(new InputEventMouseButton {
                Position = at,
                GlobalPosition = at,
                ButtonIndex = MouseButton.Right,
                Pressed = true,
                ButtonMask = MouseButtonMask.Right
            });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module rightAction fired line___");
            AssertRuntimeOutputContainsNot("___From module leftAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_empty_combination_it_should_react_to_press_motion_and_key() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // The keypad's handler uses the empty combination: every input
            // kind — press, motion, and key — reacts.
            var keypad = scene.Window("keypad");
            var at = keypad.GlobalPosition + new Vector2(5, 5);

            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");

            ClearOutput();
            Click(at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");

            ClearOutput();
            SimulateMouse(at);
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module stageAction fired line___");
            ClearSimulatedMouse();
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_modifier_condition_it_should_gate_the_reaction_on_the_modifier() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // The modifier state rides the event descriptor (the C# side maps
            // InputEventWithModifiers onto ctrlPressed & friends), so the
            // condition gates the reaction: a plain press does not fire...
            var ctrlWin = scene.Window("ctrlWin");
            var at = ctrlWin.GlobalPosition + new Vector2(5, 5);
            Click(at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module ctrlAction fired line___");

            // ...while a ctrl-modified press does.
            ClearOutput();
            viewport.PushInput(new InputEventMouseButton {
                Position = at,
                GlobalPosition = at,
                ButtonIndex = MouseButton.Left,
                Pressed = true,
                ButtonMask = MouseButtonMask.Left,
                CtrlPressed = true
            });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module ctrlAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_guard_branching_in_the_handler_it_should_narrow_by_event_kind() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // The guardWin handler branches on the surface guards directly.
            var guardWin = scene.Window("guardWin");
            var at = guardWin.GlobalPosition + new Vector2(5, 5);

            // A press takes the isMousePress() branch...
            Click(at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module guardPressAction fired line___");
            AssertRuntimeOutputContainsNot("___From module guardMotionAction fired line___");

            // ...motion the isMouseMotion() branch.
            ClearOutput();
            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module guardMotionAction fired line___");
            AssertRuntimeOutputContainsNot("___From module guardPressAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_legacy_form_handler_it_should_fire_on_press_only() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // The legacy string form fires on the press of a click...
            var legacyWin = scene.Window("legacyWin");
            var at = legacyWin.GlobalPosition + new Vector2(5, 5);
            var press = new InputEventMouseButton {
                Position = at,
                GlobalPosition = at,
                ButtonIndex = MouseButton.Left,
                Pressed = true,
                ButtonMask = MouseButtonMask.Left
            };
            viewport.PushInput(press);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module legacyAction fired line___");

            // ...the release of the same click does not re-fire it (the
            // pre-rename onClick was press-only)...
            ClearOutput();
            var release = (InputEventMouseButton)press.Duplicate();
            release.Pressed = false;
            viewport.PushInput(release);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module legacyAction fired line___");

            // ...and neither does motion over the window.
            ClearOutput();
            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module legacyAction fired line___");

            // The legacy steps plan keeps the same press-only gate.
            var planWin = scene.Window("planWin");
            var planAt = planWin.GlobalPosition + new Vector2(5, 5);
            var planPress = new InputEventMouseButton {
                Position = planAt,
                GlobalPosition = planAt,
                ButtonIndex = MouseButton.Left,
                Pressed = true,
                ButtonMask = MouseButtonMask.Left
            };
            viewport.PushInput(planPress);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module planAction fired line___");

            // ...the release of the same click does not re-fire the plan
            // either (the press-only gate covers the steps form as well).
            ClearOutput();
            var planRelease = (InputEventMouseButton)planPress.Duplicate();
            planRelease.Pressed = false;
            viewport.PushInput(planRelease);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module planAction fired line___");

            // ...and neither does motion over the window.
            ClearOutput();
            Move(viewport, planAt);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module planAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_legacy_form_key_input_it_should_fire_on_press_only() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            // The legacy string-form key gate mirrors the mouse-button gate:
            // the key press fires the action...
            var legacyWin = scene.Window("legacyWin");
            SimulateMouse(legacyWin.GlobalPosition + new Vector2(5, 5));
            await runner.SimulateFrames(1);
            // Hygiene: drop any stray emission from the hover/motion frames so a
            // false negative below cannot be masked (the press must fire it).
            ClearOutput();
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module legacyAction fired line___");

            // ...while the release of the same key does not re-fire it.
            ClearOutput();
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = false });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module legacyAction fired line___");
            ClearSimulatedMouse();
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_motion_over_a_legacy_window_inside_a_js_handler_host_it_should_propagate_to_the_host() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // motionHost (JS handler, motion predicate) contains the legacy
            // string-form motionLegacyChild division (a Pass-filter panel).
            // The legacy form never marks motion handled, so the event must
            // bubble up to the host's handler; the legacy division itself
            // stays silent on motion. The point sits in the division's
            // interior, clear of the 6px edge hit zones.
            var motionHost = scene.Window("motionHost");
            var at = motionHost.GlobalPosition + new Vector2(10, 10);

            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module motionHostAction fired line___");
            AssertRuntimeOutputContainsNot("___From module motionLegacyChildAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    void Click(Vector2 globalPos) {
        var press = new InputEventMouseButton {
            Position = globalPos,
            GlobalPosition = globalPos,
            ButtonIndex = MouseButton.Left,
            Pressed = true,
            ButtonMask = MouseButtonMask.Left
        };
        runner.Scene().GetViewport().PushInput(press);
        var release = (InputEventMouseButton)press.Duplicate();
        release.Pressed = false;
        runner.Scene().GetViewport().PushInput(release);
    }
}
