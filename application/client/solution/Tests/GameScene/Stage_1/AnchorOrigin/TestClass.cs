using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_1.AnchorOrigin;

[TestSuite]
public partial class AnchorOrigin : Steps {
    [TestCategory("Step_1")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_anchor_origin_it_should_place_the_window_by_top_left_or_center() {
        try {
            CleanupArchive();
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/stage-bg.png", "stage-bg.png")
                .AddFileToArchive("module/xy-default-bg.png", "xy-default-bg.png")
                .AddFileToArchive("module/xy-center-bg.png", "xy-center-bg.png")
                .AddFileToArchive("module/anchor-default-bg.png", "anchor-default-bg.png")
                .AddFileToArchive("module/anchor-center-bg.png", "anchor-center-bg.png")
                .AddFileToArchive("module/ac-default-bg.png", "ac-default-bg.png")
                .AddFileToArchive("module/ac-center-bg.png", "ac-center-bg.png")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            // Every panel lives inside the 900x900 host window at (50, 50);
            // all asserted positions are host-local (or, for ac-center,
            // scaffolding-parent-local).
            // x/y branch: the default keeps the top-left corner semantics;
            // anchorOrigin "center" places the window's center on (600, 150).
            scene.AssertPanelThat("xy-default").IsPositionEqual(100, 100);
            scene.AssertPanelThat("xy-center").IsPositionEqual(550, 100);

            // anchor branch: anchors resolve against the host's rect; the
            // center origin shifts by half the window size.
            scene.AssertPanelThat("anchor-default").IsPositionEqual(0, 0);
            scene.AssertPanelThat("anchor-center").IsPositionEqual(400, 400);

            // anchorChild branch: the host anchors its first child at
            // "bottom-left" => (0, 800); the scaffolding parent anchors its
            // first child at "top" with the center origin => (100, -50).
            scene.AssertPanelThat("ac-default").IsPositionEqual(0, 800);
            scene.AssertPanelThat("ac-center").IsPositionEqual(100, -50);

            // Per-window screenshot proofs: every window sits fully inside
            // the host and carries a unique solid-color checkerboard
            // (0.5 alpha); the host itself wears a gray checker.
            AssertWindowScreenshot("stage", "stage.png");
            AssertWindowScreenshot("xy-default", "xy_default.png");
            AssertWindowScreenshot("xy-center", "xy_center.png");
            AssertWindowScreenshot("anchor-default", "anchor_default.png");
            AssertWindowScreenshot("anchor-center", "anchor_center.png");
            AssertWindowScreenshot("ac-default", "ac_default.png");
            AssertWindowScreenshot("ac-center", "ac_center.png");

            // Whole-viewport capture: the host window with all six checker
            // panels inside it, showing where each starts and ends.
            AssertScreenshot("viewport.png");
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }
}