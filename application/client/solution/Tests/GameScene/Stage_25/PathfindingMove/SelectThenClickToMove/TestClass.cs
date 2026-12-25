using Godot;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.SelectThenClickToMove;

[TestSuite]
public partial class TestClass : Steps {
    // Field geometry is deterministic: a 270x270 areaOutlineView over a 10x10
    // group => 27 px cells; a click at local (cx*27 + 13, cy*27 + 13) is the
    // CENTER of cell (cx, cy) for both the click->cursor resolver
    // ((int)(local/270*10)) and the item renderer (position = cell*27).
    const int Cell = 27;

    [TestCategory("Stage_25")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_two_units_selecting_a_unit_then_clicking_the_field_moves_it() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/field_bg.png", "field_bg.png")
            .AddFileToArchive("module/probe_bg.png", "probe_bg.png")
            .AddFileToArchive("module/unit1.png", "unit1.png")
            .AddFileToArchive("module/unit2.png", "unit2.png")
            .AddFileToArchive("module/unit1-sel.png", "unit1-sel.png")
            .AddFileToArchive("module/unit2-sel.png", "unit2-sel.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);

        // The host window carries the checkerboard; the nested areaOutlineView is
        // the click/cell-geometry surface (cells = view/10 = 27 px).
        var field = scene.Window("field-view");

        // START: unit-1 at (1,1), unit-2 at (8,2). The selection UI slot
        // starts on unit-1 and the probe field binds the slot label.
        // The marker nodes sit at exactly cell*27 inside the field window.
        AssertUnitCell(scene, field, "unit-1", 1, 1);
        AssertUnitCell(scene, field, "unit-2", 8, 2);
        scene.AssertPanelThat("sel").HasContentText("unit-1");
        scene.AssertPanelThat("u1x").HasContentText("1");
        scene.AssertPanelThat("u1y").HasContentText("1");
        scene.AssertPanelThat("u2x").HasContentText("8");
        scene.AssertPanelThat("u2y").HasContentText("2");

        // START captures: the field window (teal checkerboard + both unit
        // markers on their cells; unit-1 wears the white selection ring
        // because the slot starts on it) and the probe window (purple
        // checkerboard + initial readouts).
        AssertWindowScreenshot("field", "field_start.png");
        AssertWindowScreenshot("probe", "probe_start.png");

        // SELECT unit-1: click its marker on the field window (the marker
        // covers the cell and carries its own onInputWhileHovered -> emitSetter). The
        // slot already holds unit-1, so the label stays put.
        await ClickFieldCell(field, 1, 1);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("sel").HasContentText("unit-1");
        // Selection alone moves nothing. The selection border is rendered
        // on the entity's marker (slot-driven background swap).
        AssertUnitCell(scene, field, "unit-1", 1, 1);
        AssertWindowScreenshot("field", "field_sel1.png");
        AssertWindowScreenshot("probe", "probe_sel1.png");

        // MOVE unit-1: click the empty cell (5,1) on the field window. The
        // selected unit-1 is commanded to pathfind there (4 steps, speed 1).
        await ClickFieldCell(field, 5, 1);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("u1x").HasContentText("2");
        scene.AssertPanelThat("u1y").HasContentText("1");
        // unit-2 is untouched by the first command.
        scene.AssertPanelThat("u2x").HasContentText("8");
        scene.AssertPanelThat("u2y").HasContentText("2");
        // The marker node physically advanced one cell (27 px).
        AssertUnitCell(scene, field, "unit-1", 2, 1);
        // The goal keys are published while the walk is live.
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("5");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("1");

        // CHANGE 1: unit-1 one step along its route.
        AssertWindowScreenshot("field", "field_u1_c1.png");

        // Steps 2..4 walk unit-1 to (5,1); arrival removes the goal keys.
        for (int i = 2; i <= 4; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        scene.AssertPanelThat("u1x").HasContentText("5");
        scene.AssertPanelThat("u1y").HasContentText("1");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");
        AssertUnitCell(scene, field, "unit-1", 5, 1);
        AssertUnitCell(scene, field, "unit-2", 8, 2);

        // RESULT 1: unit-1 arrived on its clicked cell; the field capture
        // shows the magenta marker parked at (5,1) on the teal checkerboard.
        AssertWindowScreenshot("field", "field_u1_arrived.png");
        AssertWindowScreenshot("probe", "probe_u1_arrived.png");

        // SELECT unit-2: click its cell (8,2) — the selection switches.
        await ClickFieldCell(field, 8, 2);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("sel").HasContentText("unit-2");
        // The ring moved to unit-2; unit-1 reverted to its plain sprite.
        AssertWindowScreenshot("field", "field_sel2.png");
        AssertWindowScreenshot("probe", "probe_sel2.png");

        // MOVE unit-2: click the empty cell (8,7) — 5 steps down.
        await ClickFieldCell(field, 8, 7);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("u2x").HasContentText("8");
        scene.AssertPanelThat("u2y").HasContentText("3");
        // unit-1 stays frozen on its goal while unit-2 walks.
        scene.AssertPanelThat("u1x").HasContentText("5");
        scene.AssertPanelThat("u1y").HasContentText("1");
        AssertUnitCell(scene, field, "unit-2", 8, 3);

        // CHANGE 2: unit-2 one step from its start.
        AssertWindowScreenshot("field", "field_u2_c1.png");

        // Steps 2..5 walk unit-2 to (8,7); arrival removes its goal keys.
        for (int i = 2; i <= 5; i++) {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        scene.AssertPanelThat("u2x").HasContentText("8");
        scene.AssertPanelThat("u2y").HasContentText("7");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-2", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-2", "moveGoalY")).IsEqual("");
        AssertUnitCell(scene, field, "unit-1", 5, 1);
        AssertUnitCell(scene, field, "unit-2", 8, 7);

        // RESULT 2: both units parked on their clicked cells; the field
        // capture shows both markers at their goals.
        AssertWindowScreenshot("field", "field_final.png");
        AssertWindowScreenshot("probe", "probe_final.png");

        // Further idle iterations change nothing (both schedules dead).
        RuntimeInterop.RunIteration(10);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("u1x").HasContentText("5");
        scene.AssertPanelThat("u1y").HasContentText("1");
        scene.AssertPanelThat("u2x").HasContentText("8");
        scene.AssertPanelThat("u2y").HasContentText("7");
        AssertWindowScreenshot("field", "field_after_noop.png");
    }

    /// Clicks the CENTER of the given field cell, exactly like a user would:
    /// a left press+release at the cell's on-screen pixel center.
    async Task ClickFieldCell(UiWindow field, int cx, int cy) {
        var pos = field.GlobalPosition + new Vector2(cx * Cell + Cell / 2f, cy * Cell + Cell / 2f);
        var viewport = runner.Scene().GetViewport();
        var press = new InputEventMouseButton {
            Position = pos, GlobalPosition = pos,
            ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left
        };
        viewport.PushInput(press);
        var release = (InputEventMouseButton)press.Duplicate();
        release.Pressed = false;
        viewport.PushInput(release);
        await runner.SimulateFrames(2);
    }

    /// Asserts the areaOutlineView marker window for the unit renders at the exact
    /// on-screen offset of the given cell (cell*27 inside the field window).
    void AssertUnitCell(AssertScene scene, UiWindow field, string unitId, int cx, int cy) {
        var item = scene.GetWindowOrNull(unitId + "-cell");
        Assertions.AssertThat(item).OverrideFailureMessage($"No marker window for {unitId}").IsNotNull();
        Assertions.AssertThat(item!.GlobalPosition - field.GlobalPosition)
            .IsEqual(new Vector2(cx * Cell, cy * Cell));
    }
}