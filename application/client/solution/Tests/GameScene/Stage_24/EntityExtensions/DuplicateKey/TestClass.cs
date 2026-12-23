using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.DuplicateKey;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_24")]
    [TestCase]
    [RequireGodotRuntime]
    public void Given_a_duplicate_extension_key_it_should_be_rejected() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible().ProcessArchive();
        AssertRuntimeOutputContains("runtime.extensions: duplicate vector2 key \"position\"");
    }
}
