using Godot;
using NewGameProject.UI;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackView;

[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_21")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_track_and_header_lengths_they_should_resolve_the_geometry()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json").AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/member.png", "member.png").AddFileToArchive("module/window-bg.png", "window-bg.png").EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);

        AssertPanelThat(scene.Root.FindWindowById("tracks:item:track-member")!).IsNonNull().IsPositionEqual(40, 35).ViewportIsSize(40, 25);
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewEmpty:tracks:-1:0")!).IsNonNull().IsPositionEqual(10, 10).ViewportIsSize(30, 25).HasBackgroundTexture();
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewEmpty:tracks:0:0")!).IsNonNull().IsPositionEqual(40, 10).ViewportIsSize(40, 25);
        Assertions.AssertThat(scene.Root.FindWindowById("$$trackViewEmpty:tracks:0:1") == null).IsTrue();
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:top:-1")!).IsNonNull().IsPositionEqual(10, 0).ViewportIsSize(30, 10);
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:top:0")!).IsNonNull().IsPositionEqual(40, 0).ViewportIsSize(40, 10);
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:left:0")!).IsNonNull().IsPositionEqual(0, 10).ViewportIsSize(10, 25);
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:left:1")!).IsNonNull().IsPositionEqual(0, 35).ViewportIsSize(10, 25);
    }

    [TestCategory("Stage_21")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_header_mutations_they_should_round_trip()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js").AddFileToArchive("module/manifest.json", "manifest.json").AddFileToArchive("module/item.png", "item.png").AddFileToArchive("module/member.png", "member.png").AddFileToArchive("module/window-bg.png", "window-bg.png").EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        var window = scene.Root.FindWindowById("track-view-window");
        AssertPanelThat(window!).IsNonNull().IsPositionEqual(100, 100).ViewportIsSize(200, 110).HasBackgroundTexture();
        AssertPanelThat(scene.Root.FindWindowById("tracks:item:track-member")!).IsNonNull().IsPositionEqual(40, 35).ViewportIsSize(40, 25);
        const string header = "$$trackViewHeader:tracks:top:-1";
        const string text = header + ":text";
        AssertPanelThat(scene.Root.FindWindowById(header)!).IsNonNull().IsPositionEqual(10, 0).ViewportIsSize(30, 10).HasContentText("Old");
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:top:0")!).IsNonNull().IsPositionEqual(40, 0);
        await AssertPanelThat(window!).AssertRenderMatches("tracks_initial.png", 0f);
        // Consume any initial pending delta before testing the mutation.
        var old = RuntimeInterop.FetchUiDelta();
        if (old != IntPtr.Zero) RuntimeInterop.FreeUiDelta(old);
        RuntimeInterop.UiTrackViewAction("ui:trackView:rename", "{\"view\":\"tracks\",\"axis\":\"column\",\"index\":-1,\"name\":\"New\"}");
        var delta = RuntimeInterop.FetchUiDelta();
        var rename = UiSlab.ReadDelta(delta)!;
        RuntimeInterop.FreeUiDelta(delta);
        Assertions.AssertThat(rename.Ops.Any(o => o.Op == "update" && o.Node.Id == text && o.Node.Value == "New")).IsTrue();
        Assertions.AssertThat(rename.Ops.Any(o => (o.Op == "remove" ? o.Id : o.Node.Id) == text && (o.Op == "remove" || o.Op == "add"))).IsFalse();
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(10);
        window = scene.Root.FindWindowById("track-view-window");
        AssertPanelThat(scene.Root.FindWindowById(header)!).HasContentText("New");
        await AssertPanelThat(window!).AssertRenderMatches("tracks_renamed.png", 0f);
        RuntimeInterop.UiTrackViewAction("ui:trackView:resize", "{\"view\":\"tracks\",\"axis\":\"column\",\"index\":-1,\"length\":50}");
        delta = RuntimeInterop.FetchUiDelta();
        var resize = UiSlab.ReadDelta(delta)!;
        RuntimeInterop.FreeUiDelta(delta);
        var resized = resize.Ops.Single(o => o.Op == "update" && o.Node.Id == header).Node;
        using var options = System.Text.Json.JsonDocument.Parse(resized.OptionsJson!);
        Assertions.AssertThat(options.RootElement.GetProperty("width").GetSingle()).IsEqual(50f);
        Assertions.AssertThat(resize.Ops.Any(o => (o.Op == "remove" ? o.Id : o.Node.Id) == header && (o.Op == "remove" || o.Op == "add"))).IsFalse();
        var shifted = resize.Ops.Single(o => o.Op == "update" && o.Node.Id == "$$trackViewHeader:tracks:top:0").Node;
        using var shiftedOptions = System.Text.Json.JsonDocument.Parse(shifted.OptionsJson!);
        Assertions.AssertThat(shiftedOptions.RootElement.GetProperty("x").GetSingle()).IsEqual(60f);
        scene.Root.ForceFullPaint();
        await runner.SimulateFrames(10);
        window = scene.Root.FindWindowById("track-view-window");
        AssertPanelThat(scene.Root.FindWindowById("tracks:item:track-member")!).IsPositionEqual(60, 35);
        AssertPanelThat(scene.Root.FindWindowById(header)!).ViewportIsSize(50, 10);
        AssertPanelThat(scene.Root.FindWindowById("$$trackViewHeader:tracks:top:0")!).IsPositionEqual(60, 0);
        await AssertPanelThat(window!).AssertRenderMatches("tracks_resized.png", 0f);
    }
}
