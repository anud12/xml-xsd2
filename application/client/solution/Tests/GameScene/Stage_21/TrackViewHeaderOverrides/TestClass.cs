using GdUnit4.Examples.Basics.Setup.Sources.UI;
using NewGameProject.Tests.XUnit;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackViewHeaderOverrides;

[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_21")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_header_overrides_they_should_preserve_defaults_and_insets()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/window-bg.png", "window-bg.png")
            .AddFileToArchive("module/member.png", "member.png").EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        RuntimeInterop.RunIteration(1);
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(5);
        var top0 = scene.Root.FindWindowById("$$trackViewHeader:tracks:top:0")!;
        var top1 = scene.Root.FindWindowById("$$trackViewHeader:tracks:top:1")!;
        var left0 = scene.Root.FindWindowById("$$trackViewHeader:tracks:left:0")!;
        var left1 = scene.Root.FindWindowById("$$trackViewHeader:tracks:left:1")!;
        AssertPanelThat(top0).IsNonNull().HasContentText("A").IsPositionEqual(20, 0);
        AssertPanelThat(top1).IsNonNull().HasContentText("Custom B").IsPositionEqual(70, 0);
        AssertPanelThat(left0).IsNonNull().HasContentText("Row Zero").IsPositionEqual(0, 20);
        AssertPanelThat(left1).IsNonNull().HasContentText("1").IsPositionEqual(0, 70);
        AssertPanelThat(scene.Root.FindWindowById("tracks:item:member")!).IsNonNull().IsPositionEqual(20, 20).ViewportIsSize(50, 50);
        var t1 = top0.GetNode<UiTextureSurface>("background").Texture!.GetImage();
        var t2 = top1.GetNode<UiTextureSurface>("background").Texture!.GetImage();
        Assertions.AssertThat(t1.GetData().SequenceEqual(t2.GetData())).IsFalse();
        Assertions.AssertThat(t1.GetData().SequenceEqual(left0.GetNode<UiTextureSurface>("background").Texture!.GetImage().GetData())).IsTrue();
        Assertions.AssertThat(t1.GetData().SequenceEqual(left1.GetNode<UiTextureSurface>("background").Texture!.GetImage().GetData())).IsTrue();
        await AssertPanelThat(scene.Root.FindWindowById("override-host")!).AssertRenderMatches("overrides.png", 0f);
    }
}
