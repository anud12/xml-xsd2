using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using NewGameProject.UI;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_18.SlotConditionSerialization;

/// <summary>
/// Serialization-only check (no Godot runtime needed): a CONDITION in a slot —
/// whose asserted boolean is reachable only through the ifTrue/ifFalse branch
/// protocol (the condition object carries no `value` property) — must
/// serialize through that protocol in the ui.field value-binding path,
/// rendering "true"/"false" and never "undefined". The live state-leaf proxy
/// path (a raw leaf embedded in a node option) is pinned by the Rust ui test
/// `condition_slot_leaves_serialize_through_the_branch_protocol` — the binary
/// slab only carries the known panel keys, so the full-fidelity node JSON is
/// the only place that assertion survives.
/// </summary>
[TestSuite]
public partial class TestClass : Steps
{
    [TestCategory("Stage_18")]
    [TestCase]
    public void Given_a_condition_in_a_slot_it_should_serialize_through_the_branch_protocol()
    {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .EnsureDllAccessible()
            .ProcessArchive();

        var nodes = UiState.FetchState();

        // The ui.field value-binding path: the condition leaves render
        // through the branch protocol (condBool), never "undefined".
        var onField = nodes.Single(n => n.Id == "cond-on-field");
        Assertions.AssertThat(onField.Value).IsEqual("true");
        var offField = nodes.Single(n => n.Id == "cond-off-field");
        Assertions.AssertThat(offField.Value).IsEqual("false");
    }
}
