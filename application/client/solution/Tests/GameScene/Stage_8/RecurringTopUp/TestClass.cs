using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_8.RecurringTopUp;

[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Stage_8")]
    [TestCase]
    [RequireGodotRuntime]
    public void Given_an_empty_container_when_a_recurring_tick_runs_it_tops_the_container_up_without_exceeding_the_cap() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .ProcessArchive();

        // The pool starts empty.
        var pool = EntityInterop.GetEntityById("pool")!;
        Assertions.AssertThat(pool.Members("members").Length)
            .OverrideFailureMessage("the pool should start empty")
            .IsEqual(0);

        // The reoccurring tick (every 10ms) tops the pool up to 3. Advance in
        // small steps (each iteration fires the tick once) until the pool
        // fills, with a generous bound.
        for (int i = 0; i < 20 && EntityInterop.GetEntityById("pool")!.Members("members").Length < 3; i++) {
            RuntimeInterop.RunIteration(10);
        }

        pool = EntityInterop.GetEntityById("pool")!;
        Assertions.AssertThat(pool.Members("members").Length)
            .OverrideFailureMessage($"the pool did not top up to 3 (got {pool.Members("members").Length}: [{string.Join(",", pool.Members("members"))}])")
            .IsEqual(3);

        // The cap holds: further ticks must not push the pool past its max.
        for (int i = 0; i < 20; i++) {
            RuntimeInterop.RunIteration(10);
        }
        pool = EntityInterop.GetEntityById("pool")!;
        Assertions.AssertThat(pool.Members("members").Length)
            .OverrideFailureMessage($"the pool exceeded the cap of 3 (got {pool.Members("members").Length}: [{string.Join(",", pool.Members("members"))}])")
            .IsEqual(3);
    }
}