using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.DuplicateKey;

[TestSuite]
public partial class TestClass : Steps {
    [TestCase]
    [RequireGodotRuntime]
    public void DuplicateKey() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible().ProcessArchive();
        AssertRuntimeOutputContains("runtime.extensions: duplicate vector2 key \"position\"");
    }
}
