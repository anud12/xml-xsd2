using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_24.EntityExtensions.AngleBam;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_24")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_the_angle_bam_extension_reads_it_should_expose_the_values() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        var btn = scene.Window("exercise")!;
        var pos = btn.GlobalPosition + new Vector2(1, 1);
        var ev = new InputEventMouseButton { Position = pos, GlobalPosition = pos, ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left };
        runner.Scene().GetViewport().PushInput(ev);
        await runner.SimulateFrames(1);
        ev = (InputEventMouseButton)ev.Duplicate(); ev.Pressed = false;
        runner.Scene().GetViewport().PushInput(ev);
        RuntimeInterop.RunIteration(1);
        foreach (var (id, bam, deg) in new[] {
            ("east", "0", "0"),
            ("north", "16384", "90"),
            ("west", "32768", "180"),
            ("south", "49152", "270"),
            ("northeast", "8192", "45"),
            ("northwest", "24576", "135"),
            ("southeast", "57344", "315"),
            ("southwest", "40960", "225"),
            ("zero", "0", "0"),
        }) {
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "bam")).IsEqual(bam);
            Assertions.AssertThat(RuntimeInterop.ReadEntityNumberValue(id, "deg")).IsEqual(deg);
        }
    }
}
