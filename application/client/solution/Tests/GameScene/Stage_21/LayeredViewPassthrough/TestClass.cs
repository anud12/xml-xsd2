using System.Linq;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.LayeredViewPassthrough;

/// <summary>
/// Checkpoint 3 regression tests for the single-host layered fixture
/// (module/index.js, rewritten in checkpoint 2): ONE host window
/// "layer-host" with two authored sibling children — the trackView
/// "tracks" (engine reparents it into the host's auto `box`, painted below)
/// and the "members" covering window (engine places it as a LATER direct
/// child of the host, painted above). Only the covering-over-trackView
/// direction is covered here; there is deliberately no reverse-order scenario.
///
/// Every test drives real viewport pointer events (synthetic mouse button
/// press/release through the viewport, simulated-mouse hover transitions)
/// and observes the outcome through runtime log lines emitted by actions
/// fired from onInputWhileHovered / onHover handlers — never through direct FFI calls
/// or ID-only assertions. No diagnostics dumps are written (checkpoint 3
/// removed the tree-dump artifacts).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    const string LowerClick = "___LAYER_LOWER_CLICK___";
    const string UpperClick = "___LAYER_UPPER_CLICK___";
    const string LowerEnter = "___LAYER_LOWER_HOVER_ENTER___";
    const string LowerExit = "___LAYER_LOWER_HOVER_EXIT___";

    static Vector2 Center(Rect2 rect) =>
        new(rect.Position.X + rect.Size.X / 2f, rect.Position.Y + rect.Size.Y / 2f);

    int Count(string marker) => LogLines?.Count(l => l.Contains(marker)) ?? 0;

    async Task ClickAt(Vector2 global) {
        var viewport = runner.Scene().GetViewport();
        Click(viewport, global);
        Click(viewport, global, false);
        await runner.SimulateFrames(2);
        RuntimeInterop.RunIteration();
        await runner.SimulateFrames(2);
    }

    async Task<AssertScene> SetupAsync() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/item.png", "item.png")
            .AddFileToArchive("module/member.png", "member.png")
            .AddFileToArchive("module/tile.png", "tile.png")
            .AddFileToArchive("module/window-bg.png", "window-bg.png")
            .EnsureDllAccessible().ProcessArchive();
        SimulateMouse(Vector2.Zero);
        var scene = await AttachUiScene();
        RuntimeInterop.RunIteration();
        await runner.SimulateFrames(5);
        return scene;
    }

    static bool IsDescendantOf(Node node, Node ancestor) {
        for (var n = node.GetParent(); n != null; n = n.GetParent())
            if (n == ancestor) return true;
        return false;
    }

    /// Returns the direct child (branch) of `host` that contains `node`
    /// (inclusive when `node` itself is a direct child).
    static Node BranchUnder(Node node, Node host) {
        var branch = node;
        while (branch.GetParent() != null && branch.GetParent() != host)
            branch = branch.GetParent();
        return branch;
    }

    /// The runtime probe point shared by all tests: the center of the
    /// intersection of the LOWER trackView's empty cell (1,1) and the UPPER
    /// covering's empty cell (col 1, row 1). Both are passive there, and the
    /// point avoids every Stop control by construction (see module header).
    static Vector2 ProbePoint(AssertScene scene, out UiWindow trackEmpty, out UiWindow gridEmpty) {
        trackEmpty = scene.Root.FindWindowById("$$trackViewEmpty:tracks:1:1")!;
        var members = scene.Root.FindWindowById("members")!;
        // Grid cells are 30px in this layout; (15,15) offset inside cell
        // (col 1,row 1) lands at members-local (45,45).
        gridEmpty = FindDescendantContaining(
            members, members.GetGlobalRect().Position + new Vector2(45, 45), "$$gridEmpty")!;
        return Center(trackEmpty.GetGlobalRect().Intersection(gridEmpty.GetGlobalRect()));
    }

    // ---- Single host, verified stacking, overlap, passive probe -----------

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_the_layered_views_overlap_the_stacking_and_passive_probe_should_be_verified() {
        try {
            var scene = await SetupAsync();

            // ONE host only: the checkpoint-1 two-host scene must be gone.
            var host = scene.GetWindowOrNull("layer-host");
            Assertions.AssertThat(host != null)
                .OverrideFailureMessage("the authored single host 'layer-host' is missing")
                .IsTrue();
            Assertions.AssertThat(scene.GetWindowOrNull("host-a") == null)
                .OverrideFailureMessage("stale host 'host-a' must not exist anymore")
                .IsTrue();
            Assertions.AssertThat(scene.GetWindowOrNull("host-b") == null)
                .OverrideFailureMessage("stale host 'host-b' must not exist anymore")
                .IsTrue();

            // Both views are descendants of that single host.
            var tracks = scene.Root.FindWindowById("tracks");
            var members = scene.Root.FindWindowById("members");
            Assertions.AssertThat(tracks != null && IsDescendantOf(tracks!, host!))
                .OverrideFailureMessage("'tracks' must live inside the single host")
                .IsTrue();
            Assertions.AssertThat(members != null && IsDescendantOf(members!, host!))
                .OverrideFailureMessage("'members' must live inside the single host")
                .IsTrue();

            // Actual stacking order via the host's DIRECT branch indices:
            // the engine reparents the trackView into the host's auto `box`
            // while the members covering becomes a later direct child of the host.
            var box = host!.GetNodeOrNull<Control>("box");
            Assertions.AssertThat(box != null)
                .OverrideFailureMessage("the host must own the auto flow 'box'")
                .IsTrue();
            Assertions.AssertThat(tracks!.GetParent() == box)
                .OverrideFailureMessage("'tracks' must be inside the host's auto 'box'")
                .IsTrue();
            Assertions.AssertThat(members!.GetParent() == host)
                .OverrideFailureMessage("'members' must be a direct child of the host (explicit x/y placement)")
                .IsTrue();
            Assertions.AssertThat(members.GetIndex() > box!.GetIndex())
                .OverrideFailureMessage("the members covering branch must stack above the trackView branch")
                .IsTrue();
            Assertions.AssertThat(BranchUnder(tracks, host!).GetIndex() < BranchUnder(members, host!).GetIndex())
                .OverrideFailureMessage("host direct-branch order must paint tracks below members")
                .IsTrue();

            // Overlapping bounds: the views must really cover a shared area,
            // or every pass-through claim below is vacuous.
            Assertions.AssertThat(tracks.GetGlobalRect().Intersects(members.GetGlobalRect())).IsTrue();
            var overlap = tracks.GetGlobalRect().Intersection(members.GetGlobalRect());
            Assertions.AssertThat(overlap.Size.X * overlap.Size.Y > 0f)
                .OverrideFailureMessage("tracks and members must share a non-empty overlap area")
                .IsTrue();

            // Passive probe area: compute the shared-overlap probe and verify
            // every layer covering it is a pass-through control, never a Stop.
            var probe = ProbePoint(scene, out var trackEmpty, out var gridEmpty);
            Assertions.AssertThat(members.GetGlobalRect().HasPoint(probe))
                .OverrideFailureMessage("the probe must sit under the upper members covering")
                .IsTrue();
            Assertions.AssertThat(tracks.GetGlobalRect().HasPoint(probe))
                .OverrideFailureMessage("the probe must sit over the lower trackView")
                .IsTrue();
            Assertions.AssertThat(members.MouseFilter == Control.MouseFilterEnum.Pass).IsTrue();
            Assertions.AssertThat(gridEmpty.MouseFilter == Control.MouseFilterEnum.Pass)
                .OverrideFailureMessage("the upper grid empty cell must be passive at the probe")
                .IsTrue();
            Assertions.AssertThat(trackEmpty.MouseFilter == Control.MouseFilterEnum.Pass)
                .OverrideFailureMessage("the lower trackView empty cell must be passive at the probe")
                .IsTrue();

            // The probe must avoid every Stop control: the upper item cell,
            // the lower track item, and the deepest control at the probe must
            // be a passive empty cell.
            var cell = scene.Root.FindWindowById("member-cell")!;
            var item = scene.Root.FindWindowById("tracks:item:track-member")!;
            Assertions.AssertThat(!cell.GetGlobalRect().HasPoint(probe))
                .OverrideFailureMessage("probe must avoid the upper interactive item cell")
                .IsTrue();
            Assertions.AssertThat(!item.GetGlobalRect().HasPoint(probe))
                .OverrideFailureMessage("probe must avoid the lower track item")
                .IsTrue();
            var passive = FindDescendantContaining(members, probe, "$$gridEmpty");
            Assertions.AssertThat(passive != null)
                .OverrideFailureMessage("probe must sit on a passive grid empty cell")
                .IsTrue();

            // Interactive layers keep consuming filters (probe passivity is a
            // property of the empty cells, not of the items).
            Assertions.AssertThat(cell.MouseFilter == Control.MouseFilterEnum.Stop).IsTrue();
            Assertions.AssertThat(item.MouseFilter == Control.MouseFilterEnum.Stop).IsTrue();
        }
        finally { ClearSimulatedMouse(); }
    }

    /// Finds the descendant window whose (Godot-sanitized) name starts with
    /// `prefix` and whose global rect contains the point.
    static UiWindow? FindDescendantContaining(Node parent, Vector2 point, string prefix) {
        foreach (Node child in parent.GetChildren()) {
            if (child is UiWindow win) {
                if (win.Name.ToString().StartsWith(prefix, StringComparison.Ordinal) &&
                    win.GetGlobalRect().HasPoint(point))
                    return win;
                var deeper = FindDescendantContaining(win, point, prefix);
                if (deeper != null) return deeper;
            }
            else {
                var deeper = FindDescendantContaining(child, point, prefix);
                if (deeper != null) return deeper;
            }
        }
        return null;
    }

    // ---- Click pass-through at the shared overlap -------------------------

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_covering_over_a_track_view_a_click_should_reach_the_lower_view_and_the_upper_item_should_respond() {
        try {
            var scene = await SetupAsync();
            var cell = scene.Root.FindWindowById("member-cell")!;
            var probe = ProbePoint(scene, out _, out _);

            // The upper interactive item still responds to a direct click,
            // and that click must NOT leak to the lower view.
            await ClickAt(Center(cell.GetGlobalRect()));
            Assertions.AssertThat(Count(UpperClick) == 1).IsTrue();
            Assertions.AssertThat(Count(LowerClick) == 0)
                .OverrideFailureMessage("a click consumed by the upper item must not reach the lower view")
                .IsTrue();

            // The core checkpoint-3 hypothesis: a click at the shared overlap,
            // through two stacked passive layers (grid empty cell over
            // trackView empty cell), must reach the lower trackView's
            // view-level onInputWhileHovered. If it does not, run a diagnostic control
            // click on the same trackView empty cell OUTSIDE the upper layer
            // so the failure message can tell pass-through failure apart from
            // a broken view-level onInputWhileHovered.
            await ClickAt(probe);
            var throughProbe = Count(LowerClick);
            int? diagnostic = null;
            if (throughProbe == 0) {
                // trackView empty cell (1,1) spans global (90,85)-(190,130);
                // the covering spans x<=180, so x=185 is on the lower empty
                // cell with NO upper layer above it.
                await ClickAt(new Vector2(185, 100));
                diagnostic = Count(LowerClick);
            }
            Assertions.AssertThat(throughProbe == 1)
                .OverrideFailureMessage(
                    diagnostic is null
                        ? "click through the passive overlap did not reach the lower trackView"
                        : $"click through the passive overlap did not reach the lower trackView; " +
                          $"diagnostic control click outside the upper layer on the same empty cell " +
                          $"produced {diagnostic} lower-click marker(s)")
                .IsTrue();
            // The earlier upper-item click must still be accounted for exactly once.
            Assertions.AssertThat(Count(UpperClick) == 1).IsTrue();
        }
        finally { ClearSimulatedMouse(); }
    }

    // ---- Hover pass-through at the shared overlap -------------------------

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_covering_over_a_track_view_hover_should_reach_the_lower_view() {
        try {
            var scene = await SetupAsync();
            var probe = ProbePoint(scene, out _, out _);

            Assertions.AssertThat(Count(LowerEnter) == 0).IsTrue();
            HoverAt(probe);
            await runner.SimulateFrames(10);
            Assertions.AssertThat(Count(LowerEnter) == 1)
                .OverrideFailureMessage(
                    "hover over the upper covering's passive area did not reach the lower trackView")
                .IsTrue();
            HoverAt(new Vector2(0, 0));
            await runner.SimulateFrames(10);
            Assertions.AssertThat(Count(LowerExit) == 1).IsTrue();
            // Re-entering fires enter again: the pass-through is stable.
            HoverAt(probe);
            await runner.SimulateFrames(10);
            Assertions.AssertThat(Count(LowerEnter) == 2).IsTrue();
        }
        finally { ClearSimulatedMouse(); }
    }
}