using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_4.FieldValueCleanRerender;

[TestSuite]
public partial class TestClass : Steps {
    // Recursively counts the folded field's "text" labels under a window.
    static int CountTextLabels(Node node) {
        int count = 0;
        if (node is Label lbl && lbl.Name == "text") count++;
        foreach (var child in node.GetChildren()) count += CountTextLabels(child);
        return count;
    }

    [TestCategory("Stage_4")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_field_bound_to_a_tick_driven_value_the_label_shows_exactly_the_current_value() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .ProcessArchive();

        var scene = await AttachUiScene();

        // Advance the sim several periods so the bound value changes and the
        // label re-renders repeatedly (the old text must be cleared each time).
        for (int i = 0; i < 5; i++) {
            RuntimeInterop.RunIteration(10);
            await runner.SimulateFrames(1);
        }

        // The label must show exactly the current value, not a concatenation
        // of every value it has shown.
        var entityValue = RuntimeInterop.ReadEntityNumberValue("game", "property");
        var labelText = scene.Window("value-window").GetNodeOrNull<Label>("text")?.Text ?? "<no label>";
        bool matches = double.TryParse(labelText, out var labelNum)
            && double.TryParse(entityValue, out var entityNum)
            && labelNum == entityNum;
        Assertions.AssertThat(matches)
            .OverrideFailureMessage($"label text '{labelText}' does not match the current value '{entityValue}' (text is not being cleared / is accumulating)")
            .IsTrue();

        // The folded field must materialize exactly one "text" label: it must
        // never be re-materialized as a duplicate on re-render.
        var labels = CountTextLabels(scene.Window("value-window"));
        Assertions.AssertThat(labels)
            .OverrideFailureMessage($"value-window has {labels} 'text' labels (expected 1; the folded field was re-materialized as a duplicate)")
            .IsEqual(1);

        // Overwrite the bound value directly, then let the sim run again: the
        // label must show the new current value (not the old one, not both).
        RuntimeInterop.SetEntityNumberMapValue("game", "property", 20);
        for (int i = 0; i < 5; i++) {
            RuntimeInterop.RunIteration(10);
            await runner.SimulateFrames(1);
        }

        var entityValue2 = RuntimeInterop.ReadEntityNumberValue("game", "property");
        var secondText = scene.Window("value-window").GetNodeOrNull<Label>("text")?.Text ?? "<no label>";
        bool matches2 = double.TryParse(secondText, out var labelNum2)
            && double.TryParse(entityValue2, out var entityNum2)
            && labelNum2 == entityNum2;
        Assertions.AssertThat(matches2)
            .OverrideFailureMessage($"after overwriting the value, label '{secondText}' does not match the current value '{entityValue2}' (stale value or accumulation)")
            .IsTrue();
        Assertions.AssertThat(CountTextLabels(scene.Window("value-window")))
            .OverrideFailureMessage("the folded field was re-materialized as a duplicate label after the value change")
            .IsEqual(1);
    }
}