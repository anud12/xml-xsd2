using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_36.AreaQuery.FirstOverlapVertices;

/// <summary>
/// Stage_36 — the decision-10 overlap-area query (`overlapArea`): the FIRST
/// overlap's intersection polygon (deterministic order: sorted participant
/// id, then the registered area's numeric index), `none` when free. The
/// unit's 60x60 query (world 70..130 x -30..30) overlaps THREE rocks —
/// rock-a (124..156 x -16..16), rock-b (124..156 x 24..56) and rock-c
/// (80..112 x -60..-28) — and the sorted participant id picks rock-a; the
/// GHOST (94..126 x 14..46) ALSO geometrically overlaps the query but is
/// NOT a participant (and its id would sort FIRST — "ghost" &lt; "rock-a"),
/// while the far participant rock-far (4..36 x 29..61) is clear. The
/// intersection is Sutherland–Hodgman clipped and expressed in the VIEWING
/// ENTITY's local frame (the world intersection minus the live x/y),
/// centre-anchored. The probe writes the intersection's vertices (sorted by
/// x then y) + the bounding-box size to the number map; the C# side pins the
/// exact integers (rock-a's — rock-b's 6x6 strip and rock-c's 32x2 strip
/// would both fail the pins, so the FIRST pick is pinned, not inherited):
///   (24,-16), (24,16), (30,-16), (30,16) — size 6x32.
/// Geometry mirrors the cargo pin
/// `collision_area_query_ops_read_from_the_view`.
///
/// VIEWPORT PIN (the Stage_30..36 convention): the SELECTED intersection
/// RENDERS through a text probe (the Stage_33 dispatch-probe idiom — a
/// field bound to the unit's `picked` text-map key, which the probe effect
/// DERIVES from the returned region's vertices — not a hard-coded pin).
/// The DECISIVE moment is the single probe round-trip: the board crop
/// carries the pick probe ("rock-a") over the board with ALL rival markers
/// visible (rock-b / rock-c / ghost / rock-far) — the crop proves the
/// sorted-first pick (`expected/first-pick/board.png`).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_query_overlapping_three_rocks_and_a_ghost_it_should_return_the_sorted_first_intersection_exactly() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .AddFileToArchive("module/marker_green.png", "marker_green.png")
            .AddFileToArchive("module/marker_teal.png", "marker_teal.png")
            .AddFileToArchive("module/marker_pink.png", "marker_pink.png")
            // The probe's font rides the ARCHIVE (the Stage_33
            // font-in-archive constraint: the engine's font cache is static
            // and keyed by path, so an unbundled reference renders with the
            // theme default in a cold process and the leaked cached face in
            // a warm one).
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        RuntimeInterop.emitAction("probe", "{}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The FIRST overlap (rock-a — the sorted participant id beats
        // rock-b AND the third candidate rock-c, and the ghost is not a
        // participant) — the intersection (124..130, -16..16) world =
        // (24,-16)..(30,16) unit-local. The vertices sorted by x then y.
        var xs = new[] {
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovX0"),
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovX1"),
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovX2"),
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovX3"),
        };
        var ys = new[] {
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovY0"),
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovY1"),
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovY2"),
            RuntimeInterop.GetEntityNumberMapValue("unit", "ovY3"),
        };
        GD.Print($"[Stage36 FirstOverlapVertices] vertices = ({xs[0]},{ys[0]}) ({xs[1]},{ys[1]}) ({xs[2]},{ys[2]}) ({xs[3]},{ys[3]})");
        Assertions.AssertThat(string.Join(",", xs)).IsEqual("24,24,30,30");
        Assertions.AssertThat(string.Join(",", ys)).IsEqual("-16,16,-16,16");

        // The bounding-box size (the declared `getSize` surface).
        var w = RuntimeInterop.GetEntityNumberMapValue("unit", "ovW");
        var h = RuntimeInterop.GetEntityNumberMapValue("unit", "ovH");
        GD.Print($"[Stage36 FirstOverlapVertices] size = {w}x{h}");
        Assertions.AssertThat(w).IsEqual("6");
        Assertions.AssertThat(h).IsEqual("32");

        // The DECISIVE visual moment (the Stage_29 comparison flow): the
        // board crop carries the rendered pick probe ("rock-a" — the
        // sorted-first id DERIVED from the returned region) over the board
        // with ALL rival markers visible: the crop proves the sorted-first
        // pick, not a rival or the ghost. Refgen-on-missing; the second run
        // must match byte-identically.
        scene.AssertPanelThat("board")
            .ViewportIsSize(520, 240)
            .ViewportMatches("expected/first-pick/board.png");
    }
}
