using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using NewGameProject.UI;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_18.SlotSelection;

[TestSuite]
public partial class SlotSelectionTests : Steps
{
    private const string IdleFrame = "module/idle.png";
    private const string SelectedFrame = "module/selected.png";

    [TestCategory("Stage_18")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_selected_entity_it_should_change_its_animation_and_supply_action_arguments()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive(IdleFrame, "idle.png")
            .AddFileToArchive(SelectedFrame, "selected.png")
            .ProcessArchive();

        var scene = await AttachUiScene();
        await runner.SimulateFrames(2);

        async Task Click(string id)
        {
            var window = scene.Window(id);
            var point = window.GlobalPosition + window.Size / 2;
            var viewport = runner.Scene().GetViewport();
            viewport.PushInput(new InputEventMouseButton
            {
                Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Left,
                Pressed = true, ButtonMask = MouseButtonMask.Left
            });
            await runner.SimulateFrames(1);
            viewport.PushInput(new InputEventMouseButton
            {
                Position = point, GlobalPosition = point, ButtonIndex = MouseButton.Left, Pressed = false
            });
            await runner.SimulateFrames(1);
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(2);
        }

        void AssertSelection(string selected)
        {
            var field = UiState.FetchState().Single(node => node.Id == "selected-entity");
            Assertions.AssertThat(field.Value).IsEqual(selected);
            scene.AssertPanelThat("use-selection")
                .HasContentText(selected)
                .ViewportMatches($"visuals/label-{selected}.png");
            foreach (var id in new[] { "entity-a", "entity-b", "entity-c" })
            {
                var isSelected = id == selected;
                var visual = isSelected ? "selected" : "idle";
                scene.AssertPanelThat($"select-{id}")
                    .BackgroundMatches(isSelected ? SelectedFrame : IdleFrame)
                    .ViewportMatches($"visuals/{id}-{visual}.png");
            }
        }

        double Touched(string id) => double.Parse(RuntimeInterop.ReadEntityNumberValue(id, "touched"));

        AssertSelection("none");
        await Click("select-entity-a");
        AssertSelection("entity-a");
        Assertions.AssertThat(Touched("entity-a")).IsEqual(0.0);
        await Click("use-selection");
        Assertions.AssertThat(Touched("entity-a")).IsEqual(1.0);

        await Click("select-entity-b");
        AssertSelection("entity-b");
        await Click("use-selection");
        Assertions.AssertThat(Touched("entity-a")).IsEqual(1.0);
        Assertions.AssertThat(Touched("entity-b")).IsEqual(2.0);
        Assertions.AssertThat(Touched("entity-c")).IsEqual(0.0);
    }
}
