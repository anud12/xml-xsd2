using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_36.AreaQuery.RenderedRegion;

/// <summary>
/// Stage_36 — the decision-10 overlap region RENDERED as the true polygon,
/// with BOTH input shapes alongside: the unit's DIAMOND query (world
/// (60,44),(100,4),(140,44),(100,84)) overlaps BOTH rock-a's 48x48 footprint
/// (116..164 x 20..68) AND rock-b's (76..124 x -12..28); `overlapArea`
/// returns the sorted-FIRST (rock-a) intersection TRIANGLE world
/// (116,20),(140,44),(116,68) = unit-local (16,-24),(40,0),(16,24) — rock-b's
/// triangle (-24,-16),(24,-16),(0,-40) is NOT picked. The GHOST (44..76 x
/// 28..60) geometrically overlaps the query but is NOT a participant — it
/// sits in the view group yet renders NOTHING (invisible, no render-channel
/// area); the far participant rock-far (4..36 x 29..61) is not in the view
/// group at all (absent). The probe writes the render-channel areas
/// (`__query`, the two `__rockShape`s, `__overlap`); the areaOutline view
/// re-reads them every tick and renders the query diamond (blue), the two
/// rock rects (green) and — on top — the amber intersection triangle; the
/// viewport pin crops the board (the scene grew — the reference was
/// regenerated; the second run must match byte-identically).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_query_overlapping_two_rocks_and_a_ghost_it_should_render_the_sorted_first_intersection_region() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();

        RuntimeInterop.emitAction("probe", "{}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The probe wrote the render-channel shapes: the declared query
        // diamond, BOTH rocks' footprints and the intersection triangle
        // (rock-a's — the sorted-first id, NOT rock-b's).
        var unitPoly = EntityInterop.GetEntityById("unit")!.Polygons;
        var rockAPoly = EntityInterop.GetEntityById("rock-a")!.Polygons;
        var rockBPoly = EntityInterop.GetEntityById("rock-b")!.Polygons;
        Assertions.AssertThat(unitPoly.ContainsKey("__query")).IsTrue();
        Assertions.AssertThat(rockAPoly.ContainsKey("__rockShape")).IsTrue();
        Assertions.AssertThat(rockBPoly.ContainsKey("__rockShape")).IsTrue();
        Assertions.AssertThat(unitPoly.ContainsKey("__overlap")).IsTrue();
        GD.Print($"[Stage36 RenderedRegion] query   = {Verts(unitPoly, "__query")}");
        GD.Print($"[Stage36 RenderedRegion] rock-a  = {Verts(rockAPoly, "__rockShape")}");
        GD.Print($"[Stage36 RenderedRegion] rock-b  = {Verts(rockBPoly, "__rockShape")}");
        GD.Print($"[Stage36 RenderedRegion] overlap = {Verts(unitPoly, "__overlap")}");
        Assertions.AssertThat(Verts(unitPoly, "__query")).IsEqual("-40,0 0,-40 0,40 40,0");
        Assertions.AssertThat(Verts(rockAPoly, "__rockShape")).IsEqual("-24,-24 -24,24 24,-24 24,24");
        Assertions.AssertThat(Verts(rockBPoly, "__rockShape")).IsEqual("-24,-24 -24,24 24,-24 24,24");
        Assertions.AssertThat(Verts(unitPoly, "__overlap")).IsEqual("16,-24 16,24 40,0");

        // The GHOST is invisible and the FAR participant is absent: the
        // ghost (not a participant) holds NO polygon at all — nothing is
        // registered, nothing is written; rock-far holds only its
        // REGISTERED collision footprint and NO render-channel area (the
        // probe never writes it; it is not in the view group — the board
        // shows no trace of it).
        var ghostPoly = EntityInterop.GetEntityById("ghost")!.Polygons;
        var rockFarPoly = EntityInterop.GetEntityById("rock-far")!.Polygons;
        GD.Print($"[Stage36 RenderedRegion] ghost polygons = {ghostPoly.Count}, rock-far keys = [{string.Join(",", rockFarPoly.Keys)}]");
        Assertions.AssertThat(ghostPoly.Count).IsEqual(0);
        Assertions.AssertThat(rockFarPoly.ContainsKey("__rockShape")).IsFalse();
        Assertions.AssertThat(rockFarPoly.ContainsKey("__overlap")).IsFalse();

        // The DECISIVE visual moment capture (the Stage_29 comparison
        // flow): the board crop shows all rendered shapes — the diamond,
        // the TWO rock rects and the amber triangle (rock-a's). Refgen-on-
        // missing; the second run must match.
        scene.AssertPanelThat("board")
            .ViewportIsSize(520, 240)
            .ViewportMatches("expected/region/board.png");
    }

    // The polygon's vertices, sorted by x then y, as "x,y" joined by spaces.
    private static string Verts(IReadOnlyDictionary<string, double[][]> polys, string name) =>
        string.Join(" ", polys[name]
            .OrderBy(p => p[0]).ThenBy(p => p[1])
            .Select(p => $"{p[0]:0},{p[1]:0}"));
}
