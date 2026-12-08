using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.MissingKey;

[TestSuite]
public partial class TestClass : Steps {
    [TestCase]
    [RequireGodotRuntime]
    public void MissingKey() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible().ProcessArchive();
        AssertRuntimeOutputContains("runtime.extensions: vector2 requires a non-empty string key");
    }
}
