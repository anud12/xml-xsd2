using System.Runtime.ExceptionServices;
using CommandLine;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_2.Content.EntityTextValueContent;

[TestSuite]
public class TestClass : Steps {
    [TestCategory("Stage_2")]
    [TestCase(Timeout = 1_000)]
    [RequireGodotRuntime]
    [GodotExceptionMonitor]
    public async Task Given_panel_it_should_have_content_from_entity_string_value() {
        CleanupArchive();
        // I create a module from the first folder
        AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/texture.png", "texture.png")
            .EnsureDllAccessible()
            .ProcessArchive();


        var scene = await AttachUiScene();

        scene.AssertPanelThat("top-right")
            .IsNonNull()
            .HasContentText("textValue");
        AssertScreenshot("expected.png");
    }
}
