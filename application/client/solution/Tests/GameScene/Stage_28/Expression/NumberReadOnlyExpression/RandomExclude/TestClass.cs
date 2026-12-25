using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_28.Expression.NumberReadOnlyExpression.RandomExclude;

[TestSuite]
public partial class TestClass : Steps
{
    // The module draws 25 rejection samples over [0, 20] avoiding {3, 7, 11}
    // (the accept predicate rejects the banned values structurally), one
    // stuck draw over [5, 5] whose predicate never allows (=> absent), and
    // publishes the first accepted draw for the seeded-reproducibility tests.

    [TestCategory("Stage_28")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_an_exclusion_predicate_it_should_skip_the_excluded_values()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/texture.png", "texture.png")
            .EnsureDllAccessible()
            .ProcessArchive();

        var scene = await AttachUiScene();

        var excluded = scene.AssertPanelThat("excluded");
        var exhausted = scene.AssertPanelThat("exhausted");

        await runner.SimulateFrames(1);
        RuntimeInterop.RunIteration();
        await runner.SimulateFrames(1);

        // 25 draws over [0,20] avoiding {3,7,11}: the predicate rejects the
        // banned values structurally, so all-present ("ok") proves the
        // sampler honoured the exclusion (18 free values >> the trial cap).
        excluded.HasContentText("ok");
        // The stuck draw (domain [5,5], predicate never allows) is absent.
        exhausted.HasContentText("absent");
    }

    [TestCategory("Stage_28")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_fixed_seed_the_rejection_draw_should_be_reproducible()
    {
        try
        {
            RuntimeInterop.SetSeed(0x12345);
            CleanupArchive();
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/texture.png", "texture.png")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var first = scene.AssertPanelThat("first");

            await runner.SimulateFrames(1);
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(1);

            // Golden for seed 0x12345: the first draw rejecting {3,7,11}
            // over [0,20] (every trial consumes one LXM draw).
            first.HasContentText("19");
        }
        finally
        {
            RuntimeInterop.SetSeed(0x7FFFFFFF); // restore the default seed
        }
    }

    [TestCategory("Stage_28")]
    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_a_different_seed_the_rejection_draw_should_change()
    {
        try
        {
            RuntimeInterop.SetSeed(0x54321);
            CleanupArchive();
            AddFileToArchive("module/index.js", "index.js")
                .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
                .AddFileToArchive("module/manifest.json", "manifest.json")
                .AddFileToArchive("module/texture.png", "texture.png")
                .EnsureDllAccessible()
                .ProcessArchive();

            var scene = await AttachUiScene();

            var first = scene.AssertPanelThat("first");

            await runner.SimulateFrames(1);
            RuntimeInterop.RunIteration();
            await runner.SimulateFrames(1);

            // Golden for seed 0x54321: same predicate, different stream.
            first.HasContentText("17");
        }
        finally
        {
            RuntimeInterop.SetSeed(0x7FFFFFFF); // restore the default seed
        }
    }
}
