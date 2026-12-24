using GdUnit4;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_22.ConditionSurface;

/// <summary>
/// Stage_22 / ConditionSurface: the condition surface promised by the
/// module .d.ts (negate, and/or, ifTrue/ifFalse with .or chaining) must
/// behave on hostApi.runtime.condition.of inside a module entry. The
/// minimal hostApi shim previously under-implemented it (no negate;
/// ifTrue returned undefined), so modules using the documented
/// combinators died silently at entry.
/// </summary>
[TestSuite]
public class TestClass : Steps {
    [TestCategory("Stage_22")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_module_using_the_condition_surface_it_should_branch_as_promised() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible().ProcessArchive();

        var scene = await AttachUiScene();
        Assertions.AssertThat(scene).IsNotNull();
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // Each gate stored its taken branch's number: the condition took
        // the branch the documented combinators promise. (Parsed as
        // doubles so the native string formatting is not asserted.)
        Assertions.AssertThat(double.Parse(RuntimeInterop.GetEntityNumberMapValue("gate", "negated")))
            .IsEqual(11.0);
        Assertions.AssertThat(double.Parse(RuntimeInterop.GetEntityNumberMapValue("gate", "chained")))
            .IsEqual(22.0);
        Assertions.AssertThat(double.Parse(RuntimeInterop.GetEntityNumberMapValue("gate", "orGate")))
            .IsEqual(33.0);
        Assertions.AssertThat(double.Parse(RuntimeInterop.GetEntityNumberMapValue("gate", "ifFalseGate")))
            .IsEqual(44.0);
        Assertions.AssertThat(double.Parse(RuntimeInterop.GetEntityNumberMapValue("gate", "andGate")))
            .IsEqual(55.0);
    }
}