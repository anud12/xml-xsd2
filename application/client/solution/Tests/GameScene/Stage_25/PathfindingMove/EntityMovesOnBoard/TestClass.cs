using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_25.PathfindingMove.EntityMovesOnBoard;

[TestSuite]
public partial class TestClass : Steps {
    // Board geometry is deterministic: 10 header px + 20 px per cell, so the
    // trackView item node for unit-1 sits at exactly (10 + 20*worldX,
    // 10 + 20*worldY) inside the board view — the pixel position the
    // IsPositionEqual assertions pin down every tick.
    const string UnitNodeId = "board-view:item:unit-1";

    [TestCategory("Stage_25")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_move_command_the_board_entity_node_should_physically_move_per_tick() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/board_bg.png", "board_bg.png")
            .AddFileToArchive("module/unit.png", "unit.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        // Initial state: the unit sits at cell (0, 0); no goal is published.
        scene.AssertPanelThat("hx").HasContentText("0");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // HEADLINE: the entity node itself renders at the on-screen pixel
        // position of cell (0, 0).
        AssertUnitAt(scene, 10, 10);

        // START: the board window capture — 0.5-alpha checkerboard
        // background + the magenta unit node at cell (0, 0); the crop proves
        // the entity is visible where the position assertion says it is.
        AssertWindowScreenshot("board", "board_start.png");

        // Click the move command: the action emits move-entity for unit-1
        // with goal (3, 0) on the 10x10 grid; A* resolves a straight line.
        await ClickWindow(scene.Window("cmd"));

        // Tick 1: lazy A* resolve + one step => (1, 0); goal keys published.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        scene.AssertPanelThat("hx").HasContentText("1");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("3");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("0");

        // The node physically moved one cell right (20 px).
        AssertUnitAt(scene, 30, 10);

        // CHANGE 1: the board capture with the unit one cell from start.
        AssertWindowScreenshot("board", "board_c1.png");

        // Tick 2: (2, 0) — the node advances with every iteration.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        scene.AssertPanelThat("hx").HasContentText("2");
        scene.AssertPanelThat("hy").HasContentText("0");
        AssertUnitAt(scene, 50, 10);

        // CHANGE 2: two cells from start.
        AssertWindowScreenshot("board", "board_c2.png");

        // Tick 3: (3, 0) — arrival clears the route; the goal keys are
        // removed by the state.goal empty fire.
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        scene.AssertPanelThat("hx").HasContentText("3");
        scene.AssertPanelThat("hy").HasContentText("0");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalX")).IsEqual("");
        Assertions.AssertThat(RuntimeInterop.GetEntityNumberMapValue("unit-1", "moveGoalY")).IsEqual("");

        // The node is parked exactly on the goal cell.
        AssertUnitAt(scene, 70, 10);

        // RESULT: arrived on the goal with the goal keys removed.
        AssertWindowScreenshot("board", "board_arrived.png");
    }

    /// Asserts the trackView item node for the unit renders at the exact
    /// deterministic pixel position of the given cell (header 10 + 20/cell).
    void AssertUnitAt(AssertScene scene, float x, float y) {
        var unit = scene.Root.FindWindowById(UnitNodeId);
        Assertions.AssertThat(unit).IsNotNull();
        AssertPanelThat(unit!).IsPositionEqual(x, y);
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