using GdUnit4;
using Godot;
using NewGameProject.UI;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_7.Overflow.NativeBarLeak;

[TestSuite]
public partial class NativeBarLeakTests : Steps
{
    [TestCategory("Stage_7")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_built_in_bars_they_should_remain_invisible_while_custom_overlays_render()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/window-bg.png", "window-bg.png")
            .AddFileToArchive("module/scroll_track.png", "scroll_track.png")
            .AddFileToArchive("module/scroll_grabber.png", "scroll_grabber.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        var window = scene.Root.FindWindowById("scroll-host")!;
        var scroll = window.GetNode<ScrollContainer>("scroll");
        void Check(string phase)
        {
            foreach (var (native, name) in new (ScrollBar, string)[] {(scroll.GetHScrollBar(), "sbHOverlay"), (scroll.GetVScrollBar(), "sbVOverlay")})
            {
                var overlay = window.GetNode<ScrollBar>(name);
                Assertions.AssertThat(native.SelfModulate.A == 0).OverrideFailureMessage(phase + " native subtree alpha").IsTrue();
                Assertions.AssertThat(Math.Abs(native.Value - overlay.Value) < 0.01).OverrideFailureMessage(phase + " overlay value").IsTrue();
                Assertions.AssertThat(overlay.Visible).IsTrue();
                foreach (var slot in new[] { "scroll", "scroll_focus", "grabber", "grabber_highlight", "grabber_pressed" })
                    Assertions.AssertThat(overlay.HasThemeStyleboxOverride(slot) && overlay.GetThemeStylebox(slot) is StyleBoxTexture).OverrideFailureMessage(slot).IsTrue();
            }
        }
        Check("initial");
        for (int i = 0; i < 5; i++) { await runner.SimulateFrames(1); Check("layout " + i); }
        var topHeader = scene.Root.FindWindowById("$$trackViewHeader:content:top:0");
        var leftHeader = scene.Root.FindWindowById("$$trackViewHeader:content:left:0");
        Assertions.AssertThat(topHeader != null && leftHeader != null).IsTrue();
        Assertions.AssertThat(scroll.IsAncestorOf(topHeader) && scroll.IsAncestorOf(leftHeader)).IsTrue();
        Assertions.AssertThat(window.Size).IsEqual(new Vector2(299, 194));
        Assertions.AssertThat(scroll.GetHScrollBar().MaxValue > scroll.GetHScrollBar().Page && scroll.GetVScrollBar().MaxValue > scroll.GetVScrollBar().Page).IsTrue();
        var clone = (Control)window.Duplicate();
        ControlDuplicateState.CopyTree(window, clone);
        var clonedScroll = clone.GetNode<ScrollContainer>("scroll");
        Assertions.AssertThat(clonedScroll.GetHScrollBar().SelfModulate.A == 0 && clonedScroll.GetVScrollBar().SelfModulate.A == 0).IsTrue();
        clone.Free();
        await AssertPanelThat(window).AssertRenderMatches("native-bar-hidden.png", 0f);
        var topPosition = topHeader!.GlobalPosition;
        var leftPosition = leftHeader!.GlobalPosition;
        scroll.ScrollHorizontal = 50; scroll.ScrollVertical = 50;
        for (int i = 0; i < 5; i++) { await runner.SimulateFrames(1); Check("scroll " + i); }
        Assertions.AssertThat(scroll.ScrollHorizontal == 50 && scroll.ScrollVertical == 50).IsTrue();
        Assertions.AssertThat(topHeader.GlobalPosition).IsEqual(topPosition - new Vector2(50, 50));
        Assertions.AssertThat(leftHeader.GlobalPosition).IsEqual(leftPosition - new Vector2(50, 50));
    }
}
