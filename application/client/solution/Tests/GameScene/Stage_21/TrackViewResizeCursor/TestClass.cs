using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackViewResizeCursor;

[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_21")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_resize_capability_the_header_cursor_should_reflect_it()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/window-bg.png", "window-bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        var column = scene.Root.FindWindowById("$$trackViewHeader:resizable-tracks:top:0")!;
        var row = scene.Root.FindWindowById("$$trackViewHeader:resizable-tracks:left:0")!;
        var fixedColumn = scene.Root.FindWindowById("$$trackViewHeader:fixed-tracks:top:0")!;
        AssertPanelThat(column).IsNonNull();
        AssertPanelThat(row).IsNonNull();
        AssertPanelThat(fixedColumn).IsNonNull();

        Hover(column, column.Size / 2);
        await runner.SimulateFrames(2);
        Hover(column, new Vector2(column.Size.X - 2, column.Size.Y / 2));
        await runner.SimulateFrames(2);
        Assertions.AssertThat(column.MouseDefaultCursorShape).IsEqual(Control.CursorShape.Hsize);
        Hover(column, column.Size / 2);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(column.MouseDefaultCursorShape).IsEqual(Control.CursorShape.Arrow);
        Hover(row, new Vector2(row.Size.X / 2, row.Size.Y - 2));
        await runner.SimulateFrames(2);
        Assertions.AssertThat(row.MouseDefaultCursorShape).IsEqual(Control.CursorShape.Vsize);
        Hover(fixedColumn, new Vector2(fixedColumn.Size.X - 2, fixedColumn.Size.Y / 2));
        await runner.SimulateFrames(2);
        Assertions.AssertThat(row.MouseDefaultCursorShape).IsEqual(Control.CursorShape.Arrow);
        Assertions.AssertThat(fixedColumn.MouseDefaultCursorShape).IsEqual(Control.CursorShape.Arrow);
        ClearSimulatedMouse();
    }

    Vector2 _lastGlobal = Vector2.Zero;
    void Hover(UiWindow window, Vector2 local)
    {
        var position = window.GlobalPosition + local;
        var relative = _lastGlobal == Vector2.Zero ? Vector2.One : position - _lastGlobal;
        if (relative == Vector2.Zero) relative = Vector2.One;
        _lastGlobal = position;
        runner.Scene().GetViewport().PushInput(new InputEventMouseMotion {
            Position = position, GlobalPosition = position, Relative = relative
        });
    }
}
