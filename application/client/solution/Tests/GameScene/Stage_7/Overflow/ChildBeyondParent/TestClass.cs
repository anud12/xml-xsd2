using GdUnit4;
using Godot;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_7.Overflow.ChildBeyondParent;

/// <summary>
/// Stage_7 — parent/child CLIPPING: the contract the Ecocide selection ring
/// relies on (a 345px ring child inside the 19.2px marker panel paints
/// unclipped by default).
///
///  (a) DEFAULT: a division keeps Godot's ClipContents=false — a 240x240
///      child offset (-60,-60) inside a 120x120 parent paints BEYOND the
///      parent's rect on all four sides (the reference crop is the host
///      window, so the escaping parts are visible).
///  (b) DECLARED OVERFLOW: a FLOW child (no x/y — a positioned child is
///      added straight to the parent and escapes the clip) inside a parent
///      declaring overflow {width/height: "scroll"} clips the content
///      viewport to the parent's rect: the child is cut exactly at the
///      boundary and the scrollbars paint.
///
/// One viewport reference per case, generated on first run (refgen convention)
/// and committed beside this file.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {

    async Task<AssertScene> SetupFixture() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("panel_bg.png", "panel_bg.png")
            .AddFileToArchive("item_red.png", "item_red.png")
            .AddFileToArchive("scroll_track.png", "scroll_track.png")
            .AddFileToArchive("scroll_grabber.png", "scroll_grabber.png")
            .EnsureDllAccessible()
            .ProcessArchive();
        var scene = await AttachUiScene();
        ClearSimulatedMouse();
        return scene;
    }

    [TestCategory("Stage_7")]
    [TestCase(Timeout = 10_000)]
    [RequireGodotRuntime]
    public async Task Given_a_child_larger_than_its_parent_it_should_paint_beyond_the_parent_by_default() {
        var scene = await SetupFixture();
        scene.AssertPanelThat("child-host-default").ViewportMatches("expected-child-beyond-parent.png");
    }

    [TestCategory("Stage_7")]
    [TestCase(Timeout = 10_000)]
    [RequireGodotRuntime]
    public async Task Given_declared_overflow_it_should_clip_the_child_to_the_parent() {
        var scene = await SetupFixture();
        scene.AssertPanelThat("child-host-clipped").ViewportMatches("expected-child-clipped.png");
    }
}
