using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_0.ConditionReadOnlyExpression.InputCombinations;

/// <summary>
/// Covers the {filters|and|or|not} combination recursion of the onInput
/// entity-filter rule: each combinator gates the handler reaction exactly
/// when its truth table says so.
/// </summary>
[TestSuite]
public class TestClass : Steps {
    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_and_combination_it_should_gate_the_reaction_on_every_branch() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var andWin = scene.Window("andWin");
            var at = andWin.GlobalPosition + new Vector2(5, 5);

            // Press: kind match AND pressed hold — the reaction fires.
            var press = new InputEventMouseButton {
                Position = at,
                GlobalPosition = at,
                ButtonIndex = MouseButton.Left,
                Pressed = true,
                ButtonMask = MouseButtonMask.Left
            };
            viewport.PushInput(press);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module andAction fired line___");

            // Release: the pressed branch fails — the reaction stays silent.
            ClearOutput();
            var release = (InputEventMouseButton)press.Duplicate();
            release.Pressed = false;
            viewport.PushInput(release);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module andAction fired line___");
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
    public async Task Given_an_or_combination_it_should_react_to_the_first_matching_branch() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var orWin = scene.Window("orWin");
            var at = orWin.GlobalPosition + new Vector2(5, 5);

            // A plain press satisfies the first branch.
            ClickOnce(viewport, at, true);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module orAction fired line___");

            // The release satisfies neither branch (not pressed, no ctrl).
            ClearOutput();
            ClickOnce(viewport, at, false);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module orAction fired line___");

            // A ctrl-modified press satisfies the second branch alone.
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
            AssertRuntimeOutputContains("___From module orAction fired line___");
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
    public async Task Given_a_not_combination_it_should_react_to_everything_but_the_negated_kind() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var notWin = scene.Window("notWin");
            var at = notWin.GlobalPosition + new Vector2(5, 5);

            // A press is not motion — the reaction fires.
            ClickOnce(viewport, at, true);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module notAction fired line___");

            // Motion is the negated kind — the reaction stays silent.
            ClearOutput();
            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module notAction fired line___");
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
    public async Task Given_a_nested_combination_it_should_evaluate_the_recursion() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var nestWin = scene.Window("nestWin");
            var at = nestWin.GlobalPosition + new Vector2(5, 5);

            // Press and release of a button event both pass and( button kind,
            // not(motion) ) — the nested combination is evaluated recursively.
            ClickOnce(viewport, at, true);
            ClickOnce(viewport, at, false);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module nestAction fired line___");

            // Motion fails the button-kind branch — no reaction.
            ClearOutput();
            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module nestAction fired line___");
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
    public async Task Given_a_filters_object_it_should_gate_the_reaction_on_every_predicate() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // A top-level {filters: [...]} object is the predicate-array
            // form: a press passes the single pressed predicate.
            var filtersWin = scene.Window("filtersWin");
            var at = filtersWin.GlobalPosition + new Vector2(5, 5);
            ClickOnce(viewport, at, true);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module filtersAction fired line___");

            // The release fails the pressed predicate — the reaction
            // stays silent.
            ClearOutput();
            ClickOnce(viewport, at, false);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module filtersAction fired line___");

            // Two predicates in one leaf: every predicate must hold. A
            // plain press passes the kind predicate but fails the ctrl
            // condition — no reaction.
            var pairWin = scene.Window("filtersPairWin");
            var pat = pairWin.GlobalPosition + new Vector2(5, 5);
            ClickOnce(viewport, pat, true);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module filtersPairAction fired line___");

            // A ctrl-modified press passes both predicates — it fires.
            ClearOutput();
            viewport.PushInput(new InputEventMouseButton {
                Position = pat,
                GlobalPosition = pat,
                ButtonIndex = MouseButton.Left,
                Pressed = true,
                ButtonMask = MouseButtonMask.Left,
                CtrlPressed = true
            });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module filtersPairAction fired line___");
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
    public async Task Given_empty_combination_objects_they_should_react_to_press_motion_and_key() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            // Each empty form admits every entry — vacuously true for
            // press, motion, and key alike.
            await AssertEmptyCombinationReactToEverything(scene, viewport, "emptyOrWin", "emptyOrAction");
            await AssertEmptyCombinationReactToEverything(scene, viewport, "emptyAndWin", "emptyAndAction");
            await AssertEmptyCombinationReactToEverything(scene, viewport, "emptyFiltersWin", "emptyFiltersAction");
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
    public async Task Given_a_not_combination_over_a_compound_branch_it_should_negate_the_whole_branch() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var notWin = scene.Window("notCompoundWin");
            var at = notWin.GlobalPosition + new Vector2(5, 5);

            // A press is neither motion nor key — the negated or-branch
            // stays false and the not lets the reaction through.
            ClickOnce(viewport, at, true);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module notCompoundAction fired line___");

            // Motion satisfies the or's first branch — the not is false.
            ClearOutput();
            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module notCompoundAction fired line___");

            // A key satisfies the or's second branch — the not is false.
            ClearOutput();
            SimulateMouse(at);
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module notCompoundAction fired line___");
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
    public async Task Given_a_deeply_nested_mixed_combination_it_should_evaluate_the_recursion() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();
            var viewport = runner.Scene().GetViewport();

            var deepWin = scene.Window("deepNestWin");
            var at = deepWin.GlobalPosition + new Vector2(5, 5);

            // Press: the and-branch holds (not-motion + isButton), so the
            // or lets the reaction through.
            ClickOnce(viewport, at, true);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module deepNestAction fired line___");

            // Key: the and-branch fails the isButton predicate, but the
            // or's key-branch lets the reaction through.
            ClearOutput();
            SimulateMouse(at);
            scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains("___From module deepNestAction fired line___");
            ClearSimulatedMouse();

            // Motion: the not-motion predicate kills the and-branch and
            // there is no key — the reaction stays silent.
            ClearOutput();
            Move(viewport, at);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot("___From module deepNestAction fired line___");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    /// <summary>
    /// Drives one window's hovered panel through press, motion, and key and
    /// asserts the reaction fires for every kind — the empty-combination
    /// contract shared by {filters: []}, {and: []}, and {or: []}.
    /// </summary>
    async Task AssertEmptyCombinationReactToEverything(AssertScene scene, Viewport viewport, string windowId, string action) {
        var win = scene.Window(windowId);
        var at = win.GlobalPosition + new Vector2(5, 5);

        // Motion reacts — the empty combination has no branch to fail.
        Move(viewport, at);
        await runner.SimulateFrames(1);
        AssertRuntimeOutputContains($"___From module {action} fired line___");

        // Press reacts. The release that follows is not an assertion but
        // keeps the engine's motion routing honest: an unreleased press
        // captures subsequent motion events onto the pressed control, which
        // would starve the next window's motion step.
        ClearOutput();
        ClickOnce(viewport, at, true);
        await runner.SimulateFrames(1);
        AssertRuntimeOutputContains($"___From module {action} fired line___");
        ClearOutput();
        ClickOnce(viewport, at, false);
        await runner.SimulateFrames(1);

        // A key reacts too.
        ClearOutput();
        SimulateMouse(at);
        scene.Root._UnhandledKeyInput(new InputEventKey { Keycode = Key.A, Pressed = true });
        await runner.SimulateFrames(1);
        AssertRuntimeOutputContains($"___From module {action} fired line___");
        ClearSimulatedMouse();
    }

    void ClickOnce(Viewport viewport, Vector2 globalPos, bool pressed) {
        viewport.PushInput(new InputEventMouseButton {
            Position = globalPos,
            GlobalPosition = globalPos,
            ButtonIndex = MouseButton.Left,
            Pressed = pressed,
            ButtonMask = pressed ? MouseButtonMask.Left : 0
        });
    }
}