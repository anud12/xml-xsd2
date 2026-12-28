using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_2.DecorativePassthrough;

// A large DECORATIVE panel (no input handler of its own) covering other
// layers must not capture presses: its rectangle is purely decorative.
// The suite pins the engine contract behind that (bare divisions are
// input-transparent and their flow containers mirror the passivity):
//   1. a press on the panel's bare overhang (nothing interactive beneath)
//      fires NO action — it dies on the layers below, not on the panel;
//   2. a press on an interactive panel painted UNDER the decorative
//      overhang reaches it (the host's own handler never sees it);
//   3. the host's bare region still works (sanity).
// Before the contract, the decorative panel's box re-admitted the press and
// bubbled it into the host's handler (case 2 fired the host instead of the
// pad), and the bare overhang re-routed presses into the host too.
[TestSuite]
public partial class TestClass : Steps {
    const string HostLine = "___From module hostAction fired line___";
    const string PadLine = "___From module padAction fired line___";

    [TestCategory("Stage_2")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_decorative_panel_over_an_interactive_one_it_should_not_capture_presses() {
        CleanupArchive();
        try {
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/texture.png", "texture.png")
                .AddFileToArchive("module/texture_2.png", "texture_2.png")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var host = scene.Window("host");
            var pad = scene.Window("pad");
            var deco = scene.Window("deco");

            // 1. The decorative panel's bare overhang — inside its rect but
            //    outside the host's and the pad's: purely decorative.
            ClickAt(deco.GlobalPosition + deco.Size * 0.85f);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContainsNot(HostLine);
            AssertRuntimeOutputContainsNot(PadLine);

            // 2. The pad sits UNDER the decorative panel's overhang (the
            //    panel paints over it): the press reaches the pad, and the
            //    host's handler never sees it.
            ClickAt(pad.GlobalPosition + pad.Size / 2f);
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains(PadLine);
            AssertRuntimeOutputContainsNot(HostLine);

            // 3. The host's bare region (not covered by the panel) works.
            ClickAt(host.GlobalPosition + new Vector2(10, 10));
            await runner.SimulateFrames(1);
            AssertRuntimeOutputContains(HostLine);
        }
        catch (Exception e) {
            Assertions.AssertThat(true)
                .OverrideFailureMessage($"Error: {e.Message}\n{e.StackTrace}")
                .IsFalse();
        }
    }

    void ClickAt(Vector2 global) {
        var press = new InputEventMouseButton {
            Position = global,
            GlobalPosition = global,
            ButtonIndex = MouseButton.Left,
            Pressed = true,
            ButtonMask = MouseButtonMask.Left,
        };
        runner.Scene().GetViewport().PushInput(press);
        var release = (InputEventMouseButton)press.Duplicate();
        release.Pressed = false;
        runner.Scene().GetViewport().PushInput(release);
    }
}