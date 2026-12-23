using Godot;
using NewGameProject.Tests.XUnit;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackViewScroll;

[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_21")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_track_view_it_should_scroll_in_both_axes()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/window-bg.png", "window-bg.png")
            .AddFileToArchive("module/scroll_track.png", "scroll_track.png").AddFileToArchive("module/scroll_grabber.png", "scroll_grabber.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(10);
        var window = scene.Root.FindWindowById("scroll-host")!;
        var division = scene.Root.FindWindowById("tracks")!;
        AssertPanelThat(division).IsNonNull().HasOverflow("scroll", "scroll");
        var scroll = division.GetNodeOrNull<ScrollContainer>("scroll");
        Assertions.AssertThat(scroll).IsNotNull();
        void CheckScrollbars(string phase)
        {
            foreach (var (native, name) in new (ScrollBar, string)[] { (scroll!.GetHScrollBar(), "sbHOverlay"), (scroll.GetVScrollBar(), "sbVOverlay") })
            {
                var overlay = division.GetNodeOrNull<ScrollBar>(name);
                Assertions.AssertThat(overlay).IsNotNull();
                Assertions.AssertThat(native.SelfModulate.A == 0).OverrideFailureMessage(phase + " " + name + " native alpha").IsTrue();
                Assertions.AssertThat(overlay!.Visible).OverrideFailureMessage(phase + " " + name + " visible").IsTrue();
                Assertions.AssertThat(Math.Abs(native.Value - overlay.Value) < 0.01).OverrideFailureMessage(phase + " " + name + " value").IsTrue();
                foreach (var slot in new[] { "scroll", "scroll_focus", "grabber", "grabber_highlight", "grabber_pressed" })
                    Assertions.AssertThat(overlay.HasThemeStyleboxOverride(slot) && overlay.GetThemeStylebox(slot) is StyleBoxTexture).OverrideFailureMessage(name + " " + slot).IsTrue();
            }
        }
        CheckScrollbars("initial");
        Assertions.AssertThat(scroll!.GetHScrollBar().Value == 0 && scroll.GetVScrollBar().Value == 0).IsTrue();
        var content = scroll.GetNode<Control>("positioned");
        Assertions.AssertThat(content.GetCombinedMinimumSize().X > scroll.Size.X).OverrideFailureMessage($"content {content.GetCombinedMinimumSize()} scroll {scroll.Size} division {division.Size}").IsTrue();
        Assertions.AssertThat(content.GetCombinedMinimumSize().Y > scroll.Size.Y).IsTrue();
        Assertions.AssertThat(content.GetCombinedMinimumSize()).IsEqual(new Vector2(300, 200));
        Assertions.AssertThat(scroll.Position).IsEqual(new Vector2(65, 65));
        Assertions.AssertThat(scroll.Size).IsEqual(new Vector2(235, 135));
        Assertions.AssertThat(division.GlobalPosition).IsEqual(new Vector2(100, 100));
        var top = scene.Root.FindWindowById("$$trackViewHeader:tracks:top:2")!;
        var left = scene.Root.FindWindowById("$$trackViewHeader:tracks:left:1")!;
        AssertPanelThat(top).IsNonNull().IsPositionEqual(265, 0).ViewportIsSize(100, 65).HasContentText("F C");
        AssertPanelThat(left).IsNonNull().IsPositionEqual(0, 165).ViewportIsSize(65, 100).HasContentText("F R");
        var item = scene.Root.FindWindowById("tracks:item:far")!;
        Assertions.AssertThat(item).IsNotNull();
        var itemPosition = item.GlobalPosition;
        var topPosition = top.GlobalPosition;
        var leftPosition = left.GlobalPosition;
        Assertions.AssertThat(scroll.ScrollHorizontal).IsEqual(0);
        Assertions.AssertThat(scroll.ScrollVertical).IsEqual(0);
        await AssertPanelThat(window).AssertRenderMatches("scroll_initial.png", 0f);
        int maxX = (int)(scroll.GetHScrollBar().MaxValue - scroll.GetHScrollBar().Page);
        int maxY = (int)(scroll.GetVScrollBar().MaxValue - scroll.GetVScrollBar().Page);
        Assertions.AssertThat(maxX).IsEqual((int)(content.GetCombinedMinimumSize().X - scroll.GetHScrollBar().Page));
        Assertions.AssertThat(maxY).IsEqual((int)(content.GetCombinedMinimumSize().Y - scroll.GetVScrollBar().Page));
        async Task Point(int x, int y, string snapshot)
        {
            scroll.ScrollHorizontal = x;
            scroll.ScrollVertical = y;
            await runner.SimulateFrames(3);
            CheckScrollbars(snapshot);
            Assertions.AssertThat(scroll.ScrollHorizontal).IsEqual(x);
            Assertions.AssertThat(scroll.ScrollVertical).IsEqual(y);
            Assertions.AssertThat(top.GlobalPosition).IsEqual(topPosition);
            Assertions.AssertThat(left.GlobalPosition).IsEqual(leftPosition);
            Assertions.AssertThat(item.GlobalPosition).IsEqual(itemPosition - new Vector2(x, y));
            await AssertPanelThat(window).AssertRenderMatches(snapshot, 0f);
        }
        await Point(maxX, 0, "scroll_horizontal.png");
        await Point(0, maxY, "scroll_vertical.png");
        await Point(maxX, maxY, "scroll_both.png");

        var originalExtent = content.GetCombinedMinimumSize();
        RuntimeInterop.SetEntityNumberMapValue("extra", "active", 1);
        RuntimeInterop.RunIteration(1);
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(10);
        division = scene.Root.FindWindowById("tracks")!;
        content = division.GetNode<ScrollContainer>("scroll").GetNode<Control>("positioned");
        var grown = content.GetCombinedMinimumSize();
        Assertions.AssertThat(grown.X > originalExtent.X && grown.Y > originalExtent.Y).OverrideFailureMessage($"extent {originalExtent} -> {grown}").IsTrue();
        Assertions.AssertThat(scene.Root.FindWindowById("tracks:item:extra") != null).IsTrue();
        RuntimeInterop.SetEntityNumberMapValue("extra", "active", 0);
        RuntimeInterop.RunIteration(1);
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(10);
        division = scene.Root.FindWindowById("tracks")!;
        content = division.GetNode<ScrollContainer>("scroll").GetNode<Control>("positioned");
        Assertions.AssertThat(content.GetCombinedMinimumSize()).IsEqual(originalExtent);
        Assertions.AssertThat(scene.Root.FindWindowById("tracks:item:extra") == null).IsTrue();
        Assertions.AssertThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:top:2")!.GlobalPosition).IsEqual(topPosition);
    }
}
