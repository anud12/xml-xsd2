using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_14.EntityFilter.ParentsInKey;

[TestSuite]
public class ParentsInKeyTests : Steps
{
    private void AssertCheck(string key)
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible()
            .ProcessArchive();
        RuntimeInterop.RunIteration();
        Assertions.AssertThat(RuntimeInterop.ReadEntityTextValue(key == "unlisted" ? "unlisted" : "candidate", key)).IsEqual("yes");
    }

    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_a_matching_parent_chain_key_it_should_find_the_entity() => AssertCheck("match");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_a_non_matching_parent_chain_key_it_should_not_find_the_entity() => AssertCheck("noMatch");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_an_unlisted_candidate_entity_it_should_still_match_by_key() => AssertCheck("unlisted");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_an_any_parent_filter_it_should_match_any_chain_position() => AssertCheck("any");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_duplicate_chain_keys_it_should_deduplicate_the_matches() => AssertCheck("dedup");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_a_constrained_chain_order_it_should_match_only_the_ordered_chain() => AssertCheck("ordering");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_a_chained_has_entity_filter_it_should_narrow_the_matches() => AssertCheck("has");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_a_chained_find_by_filter_it_should_narrow_the_matches() => AssertCheck("find");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_malformed_and_throwing_keys_it_should_reject_them_gracefully() => AssertCheck("malformed");
    [TestCategory("Stage_14"), TestCase, RequireGodotRuntime] public void Given_composed_parent_chain_filters_it_should_combine_the_predicates() => AssertCheck("composition");
}
