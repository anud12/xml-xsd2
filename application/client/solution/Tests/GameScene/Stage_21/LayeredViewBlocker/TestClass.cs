using System.Linq;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_21.LayeredViewBlocker;

/// <summary>
/// Checkpoint o78 (D1) regression tests: the SAME single-host layered
/// fixture as Stage_21/LayeredViewPassthrough plus a third authored sibling
/// "layer-blocker" placed as a direct child of the host BETWEEN the lower
/// trackView and the upper members covering: host -> [box(tracks),
/// layer-blocker, members].
///
/// Two blocker variants, pinned by the two module flavors:
///
/// - module/ (click-capable blocker, onInputWhileHovered): the passive covering routes
///   the press to the FRONTMOST click-capable window below it — the blocker
///   itself — and never past it down to the trackView. The blocker also
///   consumes clicks on its exposed strip outside the covering natively.
///
/// - module-plain/ (plain blocker, no onInputWhileHovered, titled so it keeps its native
///   Stop filter): the genuine D1 decline case. A Stop control that is NOT a
///   click-routing candidate paints between covering and lower view; the
///   router must decline (the press keeps bubbling natively) instead of
///   firing the trackView the blocker would have swallowed.
///
/// Same observation convention as the passthrough fixture: real viewport
/// pointer events, outcomes observed through runtime log lines emitted by
/// onInputWhileHovered handler actions.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    const string LowerClick = "___LAYER_LOWER_CLICK___";
    const string BlockerClick = "___LAYER_BLOCKER_CLICK___";

    /// Control point on the exposed trackView row-0 strip (global y 40-50,
    /// above both the blocker at y>=60 and the covering at y>=50, right of
    /// the 20px headers): an empty track cell whose click reaches the lower
    /// view's onInputWhileHovered. Proves the lower view's onInputWhileHovered is observable at all
    /// in these fixtures, so a suppressed probe click is a real arbitration
    /// decision and not a dead fixture.
    static readonly Vector2 ExposedTracksPoint = new(100, 45);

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

    /// Loads one of the two blocker variants (both map to the archive's
    /// module/index.js entry).
    async Task<AssertScene> SetupAsync(string blockerVariant) {
        CleanupArchive();
        AddFileToArchive($"{blockerVariant}/index.js", "index.js")
            .AddFileToArchive($"{blockerVariant}/manifest.json", "manifest.json")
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

    /// The passthrough fixture's shared probe: center of the intersection of
    /// the LOWER trackView's empty cell (1,1) and the UPPER covering's empty
    /// cell (col 1, row 1) — passive on both tracks/members layers; in THESE
    /// fixtures the blocker covers the point as well.
    static Vector2 ProbePoint(AssertScene scene) {
        var trackEmpty = scene.Root.FindWindowById("$$trackViewEmpty:tracks:1:1")!;
        var members = scene.Root.FindWindowById("members")!;
        // Grid cells are 30px in this layout; (15,15) offset inside cell
        // (col 1,row 1) lands at members-local (45,45).
        var gridEmpty = FindDescendantContaining(
            members, members.GetGlobalRect().Position + new Vector2(45, 45), "$$gridEmpty")!;
        return Center(trackEmpty.GetGlobalRect().Intersection(gridEmpty.GetGlobalRect()));
    }

    // ---- Stack shape shared by both variants -------------------------------

    void AssertStackShape(AssertScene scene) {
        var host = scene.GetWindowOrNull("layer-host");
        Assertions.AssertThat(host != null)
            .OverrideFailureMessage("the authored single host 'layer-host' is missing")
            .IsTrue();
        var box = host!.GetNodeOrNull<Control>("box");
        var tracks = scene.Root.FindWindowById("tracks");
        var members = scene.Root.FindWindowById("members");
        var blocker = scene.Root.FindWindowById("layer-blocker");
        Assertions.AssertThat(tracks != null && members != null && blocker != null)
            .OverrideFailureMessage("tracks, members and layer-blocker must all exist")
            .IsTrue();
        Assertions.AssertThat(IsDescendantOf(tracks!, host!)).IsTrue();
        Assertions.AssertThat(IsDescendantOf(blocker!, host!)).IsTrue();
        Assertions.AssertThat(IsDescendantOf(members!, host!)).IsTrue();

        // Paint order via the host's DIRECT child indices: box(tracks) below,
        // blocker above it, members (the covering) topmost.
        Assertions.AssertThat(box != null).IsTrue();
        Assertions.AssertThat(tracks!.GetParent() == box)
            .OverrideFailureMessage("'tracks' must be inside the host's auto 'box'")
            .IsTrue();
        Assertions.AssertThat(blocker!.GetParent() == host)
            .OverrideFailureMessage("the blocker must be a direct child of the host (explicit x/y placement)")
            .IsTrue();
        Assertions.AssertThat(members!.GetParent() == host)
            .OverrideFailureMessage("'members' must be a direct child of the host (explicit x/y placement)")
            .IsTrue();
        Assertions.AssertThat(blocker.GetIndex() > box!.GetIndex())
            .OverrideFailureMessage("the blocker branch must stack above the trackView branch")
            .IsTrue();
        Assertions.AssertThat(members.GetIndex() > blocker.GetIndex())
            .OverrideFailureMessage("the covering (members) must stack above the blocker")
            .IsTrue();

        // The covering stays passive (the router's entry condition) and the
        // probe point is genuinely covered by all three layers.
        Assertions.AssertThat(members.MouseFilter == Control.MouseFilterEnum.Pass).IsTrue();
        var probe = ProbePoint(scene);
        Assertions.AssertThat(blocker.GetGlobalRect().HasPoint(probe))
            .OverrideFailureMessage("the blocker must cover the probe point")
            .IsTrue();
        Assertions.AssertThat(members.GetGlobalRect().HasPoint(probe))
            .OverrideFailureMessage("the probe must sit under the upper members covering")
            .IsTrue();
        Assertions.AssertThat(tracks.GetGlobalRect().HasPoint(probe))
            .OverrideFailureMessage("the probe must sit over the lower trackView")
            .IsTrue();
    }

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_stop_blocker_between_covering_and_lower_views_it_should_keep_the_stop_filter() {
        try {
            var scene = await SetupAsync("module");
            var blocker = scene.Root.FindWindowById("layer-blocker")!;
            AssertStackShape(scene);
            // The click-capable blocker is a native Stop consumer and must
            // never be turned passive.
            Assertions.AssertThat(blocker.MouseFilter == Control.MouseFilterEnum.Stop)
                .OverrideFailureMessage("the blocker's onInputWhileHovered window must keep the Stop filter")
                .IsTrue();
        }
        finally { ClearSimulatedMouse(); }
    }

    // ---- Click-capable blocker: routing stops AT the blocker ---------------

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_click_under_passive_covering_it_should_route_to_the_frontmost_blocker_never_past_it() {
        try {
            var scene = await SetupAsync("module");
            var probe = ProbePoint(scene);

            // The press lands on the passive covering; the blocker below it
            // is the frontmost click-capable window, so it receives the
            // routed dispatch and the trackView further below must NOT fire.
            await ClickAt(probe);
            Assertions.AssertThat(Count(BlockerClick) == 1)
                .OverrideFailureMessage(
                    "a click under the passive covering must route to the frontmost " +
                    "click-capable window below it (the blocker)")
                .IsTrue();
            Assertions.AssertThat(Count(LowerClick) == 0)
                .OverrideFailureMessage(
                    "a click under the passive covering must not be routed past the " +
                    "blocker down to the lower trackView")
                .IsTrue();

            // Control: the lower view's onInputWhileHovered IS observable in this fixture
            // (exposed trackView row-0 strip above blocker and covering).
            await ClickAt(ExposedTracksPoint);
            Assertions.AssertThat(Count(LowerClick) == 1)
                .OverrideFailureMessage(
                    "control click on the exposed trackView strip must reach the lower view " +
                    "(otherwise the fixture proves nothing)")
                .IsTrue();
            Assertions.AssertThat(Count(BlockerClick) == 1)
                .OverrideFailureMessage("the exposed control click must not reach the blocker")
                .IsTrue();
        }
        finally { ClearSimulatedMouse(); }
    }

    // ---- D1 decline: plain Stop blocker is never routed past ---------------

    [TestCategory("Stage_21")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_plain_stop_blocker_passive_covering_should_not_route_past_it() {
        try {
            var scene = await SetupAsync("module-plain");
            var blocker = scene.Root.FindWindowById("layer-blocker")!;
            AssertStackShape(scene);

            // The plain blocker (titled → pass-through-ineligible) keeps its
            // native Stop filter: it is a swallow zone, not a routing target.
            Assertions.AssertThat(blocker.MouseFilter == Control.MouseFilterEnum.Stop)
                .OverrideFailureMessage(
                    "the click-less titled blocker must keep the native Stop filter " +
                    "(must not be turned passive by the layered pass-through)")
                .IsTrue();

            // The genuine D1 case: probe click on the passive covering over
            // the plain blocker. The router must decline — the press keeps
            // bubbling natively instead of firing the trackView the blocker
            // would have swallowed if it were topmost.
            var probe = ProbePoint(scene);
            await ClickAt(probe);
            Assertions.AssertThat(Count(LowerClick) == 0)
                .OverrideFailureMessage(
                    "a click on the passive covering must not be routed past the " +
                    "intervening plain Stop blocker down to the lower trackView")
                .IsTrue();

            // Control: the lower view's onInputWhileHovered IS observable in this fixture
            // (exposed trackView row-0 strip above blocker and covering).
            await ClickAt(ExposedTracksPoint);
            Assertions.AssertThat(Count(LowerClick) == 1)
                .OverrideFailureMessage(
                    "control click on the exposed trackView strip must reach the lower view " +
                    "(otherwise the decline assertion above proves nothing)")
                .IsTrue();
        }
        finally { ClearSimulatedMouse(); }
    }
}