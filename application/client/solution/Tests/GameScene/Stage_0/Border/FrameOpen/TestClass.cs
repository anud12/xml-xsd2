using Godot;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_0.Border.FrameOpen;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_0")]
    [TestCase(Timeout = 10_000)]
    [RequireGodotRuntime]
    public async Task Given_open_frame_border_it_should_not_cover_panel_content() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/frame.png", "frame.png")
            .AddFileToArchive("module/background.png", "background.png")
            .EnsureDllAccessible()
            .ProcessArchive();

        var scene = await AttachUiScene();
        var window = scene.Window("frame-open");
        using var image = runner.Scene().GetViewport().GetTexture().GetImage();
        var center = image.GetPixel((int)(window.GlobalPosition.X + 60), (int)(window.GlobalPosition.Y + 60));
        var edge = image.GetPixel((int)(window.GlobalPosition.X + 1), (int)(window.GlobalPosition.Y + 60));
        var edge2 = image.GetPixel((int)(window.GlobalPosition.X + 2), (int)(window.GlobalPosition.Y + 60));
        // Godot's viewport pipeline transforms source colors; update this gray from the rendered edge probe.
        var backgroundColor = new Color(28f / 255, 79f / 255, 41f / 255, 1);
        var borderColor = new Color(136f / 255, 136f / 255, 136f / 255, 1);
        Assertions.AssertThat(center).IsEqual(backgroundColor);
        Assertions.AssertThat(center).IsNotEqual(borderColor);
        Assertions.AssertThat(edge).OverrideFailureMessage($"Expected border at left edge, got {edge}").IsEqual(borderColor);
        Assertions.AssertThat(edge2).OverrideFailureMessage($"Expected border at +2, got {edge2}").IsEqual(borderColor);
    }
}
