using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_0.Border;

[TestSuite]
public class TestClass : Steps {
    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public void Given_border_without_placement_it_should_raise_install_error() {
        CleanupArchive();
        AddFileToArchive("module/missing-placement.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/border.png", "border.png")
            .AddFileToArchive("module/background.png", "background.png")
            .EnsureDllAccessible()
            .ProcessArchive();

        AssertRuntimeOutputContains("border.placement must be \"inside\" or \"outside\"");
    }

    [TestCategory("Stage_0")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_panel_with_border_option_it_should_render_nine_patch_border() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/border.png", "border.png")
                .AddFileToArchive("module/background.png", "background.png")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            scene.AssertPanelThat("bordered").HasBackgroundTexture().BorderMatches("module/border.png");

        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }
}
