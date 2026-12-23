using Godot;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackViewPanel;

[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000), RequireGodotRuntime]
    public async Task Given_an_empty_cell_click_it_should_reach_the_view()
    {
        try
        {
            CleanupArchive();
            AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/window-bg.png", "window-bg.png")
                .AddFileToArchive("module/outline.png", "outline.png").AddFileToArchive("module/tooltip-bg.png", "tooltip-bg.png").AddFileToArchive("module/title-tex.png", "title-tex.png")
                .EnsureDllAccessible().ProcessArchive();
            SimulateMouse(Vector2.Zero);
            var scene = await AttachUiScene();
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(5);
            var view = scene.Root.FindWindowById("panel-tracks")!;
            Assertions.AssertThat(scene.Root.FindWindowById("$$trackViewEmpty:panel-tracks:1:1")).IsNotNull();
            AssertPanelThat(scene.Root.FindWindowById("panel-tracks:item:panel-member")!).IsPositionEqual(20, 20);
            var point = view.GlobalPosition + new Vector2(120, 95);
            Click(runner.Scene().GetViewport(), point);
            Click(runner.Scene().GetViewport(), point, false);
            await runner.SimulateFrames(2);
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(5);
            var x = double.Parse(RuntimeInterop.ReadEntityNumberValue("panel-member", "x"));
            var y = double.Parse(RuntimeInterop.ReadEntityNumberValue("panel-member", "y"));
            if (x != 1 || y != 1)
                throw new System.Exception($"Click on empty cell (1,1) did not reach the track view: expected item (1,1), actual ({x},{y}).");
            AssertPanelThat(scene.Root.FindWindowById("panel-tracks:item:panel-member")!).IsPositionEqual(70, 70);
        }
        finally { ClearSimulatedMouse(); }
    }

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000), RequireGodotRuntime]
    public async Task Given_click_and_hover_they_should_use_the_track_cells()
    {
        try
        {
            CleanupArchive();
            AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/window-bg.png", "window-bg.png")
                .AddFileToArchive("module/outline.png", "outline.png").AddFileToArchive("module/tooltip-bg.png", "tooltip-bg.png").AddFileToArchive("module/title-tex.png", "title-tex.png")
                .EnsureDllAccessible().ProcessArchive();
            SimulateMouse(Vector2.Zero);
            var scene = await AttachUiScene();
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(5);
            var view = scene.Root.FindWindowById("panel-tracks")!;
            AssertPanelThat(scene.Root.FindWindowById("panel-tracks:item:panel-member")!).IsPositionEqual(20, 20);
            var viewport = runner.Scene().GetViewport();
            async Task ClickCell(Vector2 local, double x, double y)
            {
                var p = view.GlobalPosition + local;
                Click(viewport, p);
                Click(viewport, p, false);
                await runner.SimulateFrames(2);
                RuntimeInterop.RunIteration();
                await runner.SimulateFrames(5);
                Assertions.AssertThat(double.Parse(RuntimeInterop.ReadEntityNumberValue("panel-member", "x"))).IsEqual(x);
                Assertions.AssertThat(double.Parse(RuntimeInterop.ReadEntityNumberValue("panel-member", "y"))).IsEqual(y);
            }
            // 20px leading headers; columns 50/100px and rows 50/50px.
            await ClickCell(new Vector2(95, 45), 1, 0);
            await ClickCell(new Vector2(45, 45), 0, 0);
            await ClickCell(new Vector2(95, 95), 1, 1);
            // Both coordinates in the header strips clamp to the first track keys.
            await ClickCell(new Vector2(10, 10), 0, 0);
            var point = view.GlobalPosition + new Vector2(95, 85);
            Click(viewport, point);
            Click(viewport, point, false);
            await runner.SimulateFrames(2);
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(5);
            Assertions.AssertThat(double.Parse(RuntimeInterop.ReadEntityNumberValue("panel-member", "x"))).IsEqual(1.0);
            Assertions.AssertThat(double.Parse(RuntimeInterop.ReadEntityNumberValue("panel-member", "y"))).IsEqual(1.0);
            AssertPanelThat(scene.Root.FindWindowById("panel-tracks:item:panel-member")!).IsPositionEqual(70, 70);
            HoverAt(Vector2.Zero);
            await runner.SimulateFrames(10);
            Assertions.AssertThat(scene.Root.FindWindowById("panel-tracks:hover-window")).IsNull();
            AssertScreenshot("panel_after_click.png");
            HoverAt(point);
            await runner.SimulateFrames(10);
            var tooltip = scene.Root.FindWindowById("panel-tracks:hover-window");
            Assertions.AssertThat(tooltip).IsNotNull();
            if (tooltip != null) Assertions.AssertThat(tooltip.GlobalPosition).IsEqual(point + new Vector2(12, 12));
            AssertPanelThat(tooltip!).HasContentText("Cell 1,1");
            AssertScreenshot("panel_hover.png");
            HoverAt(Vector2.Zero);
            await runner.SimulateFrames(10);
            Assertions.AssertThat(scene.Root.FindWindowById("panel-tracks:hover-window")).IsNull();
        }
        finally { ClearSimulatedMouse(); }
    }
}
