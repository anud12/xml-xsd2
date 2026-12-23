using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.TrackViewDropCell;

[TestSuite]
public class TestClass : Steps {
    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000), RequireGodotRuntime]
    public async Task Given_live_drops_they_should_distinguish_signed_keys_from_no_cell() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/drop_highlight.png", "drop_highlight.png")
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        var source = scene.Window("source");
        var target = scene.Root.FindWindowById("drop-tracks")!;
        AssertPanelThat(target).IsNonNull();
        var viewport = runner.Scene().GetViewport();
        var origin = target.GlobalPosition;
        Assertions.AssertThat(origin).IsEqual(new Vector2(200, 150));

        async Task Drop(Vector2 destination, int count, int hasCell, int col, int row) {
            var press = source.GlobalPosition + source.Size / 2f;
            var mid = press + new Vector2(20, 0);
            viewport.PushInput(new InputEventMouseButton { Position = press, GlobalPosition = press,
                ButtonIndex = MouseButton.Left, Pressed = true, ButtonMask = MouseButtonMask.Left });
            viewport.PushInput(new InputEventMouseMotion { Position = mid, GlobalPosition = mid, Relative = mid - press });
            await runner.SimulateFrames(2);
            Assertions.AssertThat(source.IsDragging).IsTrue();
            viewport.PushInput(new InputEventMouseMotion { Position = destination, GlobalPosition = destination, Relative = destination - mid });
            await runner.SimulateFrames(2);
            Assertions.AssertThat(source.DragHoverTarget == target).OverrideFailureMessage($"destination {destination}, target rect {target.GetGlobalRect()}, hover {source.DragHoverTarget?.Name}, feedback {target.FeedbackState}").IsTrue();
            viewport.PushInput(new InputEventMouseButton { Position = destination, GlobalPosition = destination,
                ButtonIndex = MouseButton.Left, Pressed = false, ButtonMask = 0 });
            await runner.SimulateFrames(2);
            RuntimeInterop.RunIteration();
            double Read(string key) => double.Parse(RuntimeInterop.ReadEntityNumberValue("drop-result", key));
            Assertions.AssertThat(Read("count")).IsEqual((double)count);
            Assertions.AssertThat(Read("droppedOnCell")).IsEqual((double)hasCell);
            if (hasCell == 1) {
                Assertions.AssertThat(Read("cellCol")).IsEqual((double)col);
                Assertions.AssertThat(Read("cellRow")).IsEqual((double)row);
            }
        }
        try {
            // Header inset 10; first (-1) track length 40; use cell centres.
            await Drop(origin + new Vector2(80, 80), 1, 1, 0, 0); // (280,230)
            await Drop(origin + new Vector2(30, 30), 2, 1, -1, -1); // (230,180)
            await Drop(origin + new Vector2(30, 5), 3, 0, 0, 0); // (230,155), top header
        } finally { ClearSimulatedMouse(); }
    }
}
