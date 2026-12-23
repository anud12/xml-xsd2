using NewGameProject.UI;
using NewGameProject.Tests.XUnit;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackViewDynamicChildren;

[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_21")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_an_entity_position_update_it_should_preserve_the_item_id()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/window-bg.png", "window-bg.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        var window = scene.Root.FindWindowById("dynamic-host")!;
        const string item = "tracks:item:moving";
        AssertPanelThat(scene.Root.FindWindowById(item)!).IsNonNull().IsPositionEqual(20, 20);
        await AssertPanelThat(window).AssertRenderMatches("dynamic_initial.png", 0f);
        var old = RuntimeInterop.FetchUiDelta();
        if (old != IntPtr.Zero) RuntimeInterop.FreeUiDelta(old);
        RuntimeInterop.SetEntityNumberMapValue("moving", "col", 2);
        RuntimeInterop.SetEntityNumberMapValue("moving", "row", 1);
        RuntimeInterop.RunIteration(1);
        var delta = RuntimeInterop.FetchUiDelta();
        Assertions.AssertThat(delta != IntPtr.Zero).IsTrue();
        var change = UiSlab.ReadDelta(delta)!;
        RuntimeInterop.FreeUiDelta(delta);
        Assertions.AssertThat(change.Ops.Any(o => o.Op == "update" && o.Node.Id == item)).IsTrue();
        Assertions.AssertThat(change.Ops.Any(o => (o.Op == "remove" ? o.Id : o.Node.Id) == item && (o.Op == "remove" || o.Op == "add"))).IsFalse();
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(10);
        AssertPanelThat(scene.Root.FindWindowById(item)!).IsNonNull().IsPositionEqual(120, 60);
        await AssertPanelThat(scene.Root.FindWindowById("dynamic-host")!).AssertRenderMatches("dynamic_after.png", 0f);

        old = RuntimeInterop.FetchUiDelta();
        if (old != IntPtr.Zero) RuntimeInterop.FreeUiDelta(old);
        RuntimeInterop.SetEntityNumberMapValue("moving", "active", 0);
        RuntimeInterop.SetEntityNumberMapValue("other", "active", 1);
        RuntimeInterop.RunIteration(1);
        delta = RuntimeInterop.FetchUiDelta();
        Assertions.AssertThat(delta != IntPtr.Zero).IsTrue();
        change = UiSlab.ReadDelta(delta)!;
        RuntimeInterop.FreeUiDelta(delta);
        Assertions.AssertThat(change.Ops.Any(o => o.Op == "remove" && o.Id == item)).IsTrue();
        Assertions.AssertThat(change.Ops.Any(o => o.Op == "add" && o.Node.Id == "tracks:item:other")).IsTrue();
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(10);
        Assertions.AssertThat(scene.Root.FindWindowById(item) == null).IsTrue();
        AssertPanelThat(scene.Root.FindWindowById("tracks:item:other")!).IsNonNull().IsPositionEqual(70, 20);
        await AssertPanelThat(scene.Root.FindWindowById("dynamic-host")!).AssertRenderMatches("membership_after.png", 0f);
    }
}
