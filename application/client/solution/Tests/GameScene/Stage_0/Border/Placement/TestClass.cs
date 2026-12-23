using Godot;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_0.Border.Placement;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_0")]
    [TestCase(Timeout = 10_000)]
    [RequireGodotRuntime]
    public async Task Given_border_placement_it_should_grow_outside_and_preserve_content() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/frame.png", "frame.png")
            .AddFileToArchive("module/background.png", "background.png")
            .EnsureDllAccessible()
            .ProcessArchive();

        var scene = await AttachUiScene();
        var inside = scene.Window("b-in");
        var outside = scene.Window("b-out");
        Assertions.AssertThat(inside.Size).IsEqual(new Vector2(100, 100));
        Assertions.AssertThat(outside.Size).IsEqual(new Vector2(130, 130));

        using var image = runner.Scene().GetViewport().GetTexture().GetImage();
        var gray = new Color(136f / 255, 136f / 255, 136f / 255, 1);
        // Godot's viewport transforms the source (32,160,64) background to (28,79,41).
        var background = new Color(28f / 255, 79f / 255, 41f / 255, 1);
        var outsideEdge = image.GetPixel((int)(outside.GlobalPosition.X + 1), (int)(outside.GlobalPosition.Y + 65));
        var outsideCenter = image.GetPixel((int)(outside.GlobalPosition.X + 20), (int)(outside.GlobalPosition.Y + 65));
        var insideEdge = image.GetPixel((int)(inside.GlobalPosition.X + 1), (int)(inside.GlobalPosition.Y + 50));
        var insideCenter = image.GetPixel((int)(inside.GlobalPosition.X + 50), (int)(inside.GlobalPosition.Y + 50));
        Assertions.AssertThat(outsideEdge).IsEqual(gray);
        Assertions.AssertThat(outsideCenter).IsEqual(background);
        Assertions.AssertThat(outsideCenter).IsNotEqual(gray);
        Assertions.AssertThat(insideEdge).IsEqual(gray);
        Assertions.AssertThat(insideCenter).IsEqual(background);
        Assertions.AssertThat(insideCenter).IsNotEqual(gray);
    }

    [TestCategory("Stage_0")]
    [TestCase(Timeout = 10_000)]
    [RequireGodotRuntime]
    public async Task Given_inside_border_and_title_it_should_inset_title_and_content() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/frame.png", "frame.png")
            .AddFileToArchive("module/background.png", "background.png")
            .EnsureDllAccessible().ProcessArchive();

        var scene = await AttachUiScene();
        var window = scene.Window("b-title");
        var title = window.GetNode<Control>("__titleBar");
        var content = window.GetNode<Control>("box");
        var origin = window.GlobalPosition;
        Assertions.AssertThat(title.GetGlobalRect()).IsEqual(new Rect2(origin + new Vector2(15, 15), new Vector2(70, 20)));
        Assertions.AssertThat(content.GetGlobalRect().Position).IsEqual(origin + new Vector2(15, 35));
        await AssertPanelThat(window).AssertRenderMatches("inside_title.png");
    }

    [TestCategory("Stage_0")]
    [TestCase(Timeout = 10_000)]
    [RequireGodotRuntime]
    public async Task Given_border_placement_it_should_inset_the_content_viewport() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/frame.png", "frame.png")
            .AddFileToArchive("module/background.png", "background.png")
            .EnsureDllAccessible()
            .ProcessArchive();

        var scene = await AttachUiScene();
        var inside = scene.Window("b-in");
        var outside = scene.Window("b-out");
        Assertions.AssertThat(inside.GlobalPosition).IsEqual(new Vector2(40, 40));
        Assertions.AssertThat(outside.GlobalPosition).IsEqual(new Vector2(200, 40));

        var insideViewport = inside.GetNodeOrNull<Control>("box");
        var outsideViewport = outside.GetNodeOrNull<Control>("box");
        Assertions.AssertThat(insideViewport != null).IsTrue();
        Assertions.AssertThat(outsideViewport != null).IsTrue();
        Assertions.AssertThat(insideViewport!.GetGlobalRect()).IsEqual(new Rect2(55, 55, 70, 70));
        Assertions.AssertThat(outsideViewport!.GetGlobalRect()).IsEqual(new Rect2(215, 55, 100, 100));
    }
}
