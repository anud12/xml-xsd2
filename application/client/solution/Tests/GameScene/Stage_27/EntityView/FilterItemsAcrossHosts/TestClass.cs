using Godot;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_27.EntityView.FilterItemsAcrossHosts;

[TestSuite]
public partial class TestClass : Steps {
    // Items are placed at (x*40 + 5, y*40 + 5) inside the host they are
    // embedded in: unit-1 at (1,1) => (45,45), unit-2 at (4,2) => (165,125).
    static Vector2 CellPos(int cx, int cy) => new Vector2(cx * 40 + 5, cy * 40 + 5);

    [TestCategory("Stage_27")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_matched_entities_the_entity_view_materializes_items_in_every_host() {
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

        var field = scene.Window("field");
        var minimap = scene.Window("minimap");

        // START: the filter (hp > 0) matches the two units, so each host
        // materializes an item per unit — base items under "field" (site 0)
        // and per-site clones (@1) under "minimap". The shrub (no hp) never
        // matches, in either host.
        AssertItem(scene, field, "unit-1-win", 1, 1);
        AssertItem(scene, field, "unit-2-win", 4, 2);
        AssertItem(scene, minimap, "unit-1-win@1", 1, 1);
        AssertItem(scene, minimap, "unit-2-win@1", 4, 2);
        Assertions.AssertThat(scene.GetWindowOrNull("shrub-win")).IsNull();
        Assertions.AssertThat(scene.GetWindowOrNull("shrub-win@1")).IsNull();

        // The slot starts on unit-1; the probe reflects it and both units'
        // live x/y.
        scene.AssertPanelThat("sel").HasContentText("unit-1");
        scene.AssertPanelThat("u1x").HasContentText("1");
        scene.AssertPanelThat("u1y").HasContentText("1");
        scene.AssertPanelThat("u2x").HasContentText("4");
        scene.AssertPanelThat("u2y").HasContentText("2");

        AssertWindowScreenshot("field", "field_start.png");
        AssertWindowScreenshot("minimap", "minimap_start.png");
        AssertWindowScreenshot("probe", "probe_start.png");

        // SELECT unit-2: click its item window. The item carries the onInputWhileHovered
        // (emitSetter writes the slot); the ringed sprite moves to unit-2 in
        // BOTH hosts — the base item and its @1 clone render independently.
        await ClickWindow(scene.Window("unit-2-win"));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("sel").HasContentText("unit-2");
        AssertWindowScreenshot("field", "field_selected2.png");
        AssertWindowScreenshot("minimap", "minimap_selected2.png");

        // KILL unit-1: the bump window's onInputWhileHovered flips hp 2 -> 0; the next
        // expansion no longer matches it, so its items are removed from BOTH
        // hosts. unit-2 (untouched by the filter change) stays.
        Click(scene.Window("bump"), new Vector2(5, 5));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("unit-1-win")).IsNull();
        Assertions.AssertThat(scene.GetWindowOrNull("unit-1-win@1")).IsNull();
        AssertItem(scene, field, "unit-2-win", 4, 2);
        AssertItem(scene, minimap, "unit-2-win@1", 4, 2);
        // The selection still names unit-2 (the slot outlives item removal).
        scene.AssertPanelThat("sel").HasContentText("unit-2");
        AssertWindowScreenshot("field", "field_killed.png");

        // REVIVE unit-1: bump again (hp 0 -> 2); the items re-materialize in
        // both hosts at their declared positions.
        Click(scene.Window("bump"), new Vector2(5, 5));
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        AssertItem(scene, field, "unit-1-win", 1, 1);
        AssertItem(scene, minimap, "unit-1-win@1", 1, 1);
        AssertItem(scene, field, "unit-2-win", 4, 2);
        AssertItem(scene, minimap, "unit-2-win@1", 4, 2);
        scene.AssertPanelThat("sel").HasContentText("unit-2");
        AssertWindowScreenshot("field", "field_revived.png");
        AssertWindowScreenshot("minimap", "minimap_revived.png");
        AssertWindowScreenshot("probe", "probe_final.png");

        // Further idle iterations change nothing (no live schedules).
        RuntimeInterop.RunIteration(10);
        await runner.SimulateFrames(2);
        AssertItem(scene, field, "unit-1-win", 1, 1);
        AssertItem(scene, minimap, "unit-1-win@1", 1, 1);
        AssertWindowScreenshot("field", "field_after_noop.png");
    }

    /// Clicks the given window at the given local offset, exactly like a user
    /// would: a left press+release at the on-screen pixel.
    void Click(UiWindow window, Vector2 local) {
        var pos = window.GlobalPosition + local;
        var viewport = runner.Scene().GetViewport();
        var press = new InputEventMouseButton {
            Position = pos, GlobalPosition = pos,
            ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left
        };
        viewport.PushInput(press);
        var release = (InputEventMouseButton)press.Duplicate();
        release.Pressed = false;
        viewport.PushInput(release);
    }

    /// Clicks the CENTER of a 30x30 item window.
    async Task ClickWindow(UiWindow window) {
        Click(window, new Vector2(15, 15));
        await runner.SimulateFrames(2);
    }

    /// Asserts the entity view's item window for the given id renders at the
    /// declared offset (cell*40 + 5) inside the given host window.
    void AssertItem(AssertScene scene, UiWindow host, string id, int cx, int cy) {
        var item = scene.GetWindowOrNull(id);
        Assertions.AssertThat(item).OverrideFailureMessage($"No item window {id}").IsNotNull();
        Assertions.AssertThat(item!.GlobalPosition - host.GlobalPosition)
            .IsEqual(CellPos(cx, cy));
    }
}