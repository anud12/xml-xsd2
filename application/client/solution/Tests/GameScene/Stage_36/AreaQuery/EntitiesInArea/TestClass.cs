using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_36.AreaQuery.EntitiesInArea;

/// <summary>
/// Stage_36 — the decision-11 area query (`overlappingEntities`): the id
/// list of ALL participants whose registered areas STRICTLY overlap the
/// unit's query area (entity-local, translated by its LIVE x/y), DEDUPED by
/// id and ordered id-ascending, the unit's own areas excluded. The probe
/// (an effect building the csv through `v.overlappingEntities(q)` — the
/// Stage_35 OverlapsRead idiom) writes the list to the unit's text map; the
/// C# side pins the exact strings:
///   q=1  60x60 centred (world 70..130 x -30..30) — STRICTLY overlaps
///        rock-a AND rock-b (rock-b carries a SECOND registered area that
///        also overlaps — the two areas collapse to ONE id) -> "rock-a,rock-b"
///   q=2  the unit's OWN 32x32 footprint (world 84..116 x -16..16) —
///        self-exclusion, nothing else reaches -> ""
///   q=3  east edge exactly on the rocks' west face (x=124) — TOUCHING is
///        NOT overlap -> ""
///   q=4  far clear of every participant -> ""
///   q=5  60x40 below the rocks' row (world 100..160 x -60..-20) — ONLY
///        rock-b's SECOND registered area overlaps it (rock-a / rock-b's
///        own footprint clear above) -> "rock-b" — the second registered
///        area participates on its own (the q=1 dedup only means something
///        because this area is real).
/// Geometry mirrors the cargo pins `entities_in_area_is_sorted_and_deduped`
/// / `entities_in_area_strict_exclusion_and_live_position`.
///
/// VIEWPORT PIN (the Stage_30..36 convention): the HIT LIST RENDERS through
/// a text probe (the Stage_33 dispatch-probe idiom — a field bound to the
/// unit's `entitiesProbe` text-map key). The DECISIVE moment is the
/// MULTI-HIT query q=6: the board crop carries the list
/// "rock-a,rock-b,rock-c" over the board with all entity markers visible
/// (`expected/triple-hit/board.png`).
/// The three follow-up scenarios extend the SAME scene (q=6..q=9):
///   q=6  multiple-entity hit — the 60x100 query (world 120..180 x -20..80)
///        spans rock-a AND rock-b AND rock-c at once -> the EXACT sorted
///        list "rock-a,rock-b,rock-c" (rock-c is created FIRST and listed
///        FIRST in the participants filter — neither order could produce
///        the id-ascending result).
///   q=7  multiple-entity collisions — the 38x40 query (world 190..228 x
///        -40..0) covers BOTH the mutually-overlapping pair rock-d
///        (184..216 x -36..-4) and rock-e (204..236 x -36..-4) ->
///        "rock-d,rock-e"; q=8 — the 8x20 query (world 206..214 x -30..-10)
///        lies STRICTLY inside their mutual overlap zone (204..216 x
///        -36..-4) ALONE and still reports BOTH -> "rock-d,rock-e" (the op
///        checks each participant against the QUERY, never pairwise — the
///        areas' mutual overlap is invisible to it).
///   q=9  some entities not colliding — the 20x20 query (world 120..140 x
///        0..20) overlaps ONLY the near participant rock-a among the
///        PARTICIPANTS (the far participant rock-far is clear) while the
///        NON-participant ghost (94..126 x 14..46) geometrically overlaps
///        it -> "rock-a" — the participant set is the SOLE source.
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    static string Probe() => RuntimeInterop.GetEntityTextMapValue("unit", "entitiesProbe");

    // The shared module mount (every test in this class archives the SAME
    // module — the scene carries all nine queries). Returns the scene so a
    // test can pin its decisive viewport moment.
    private async Task<AssertScene> MountModuleAsync() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
            .AddFileToArchive("module/marker_green.png", "marker_green.png")
            .AddFileToArchive("module/marker_blue.png", "marker_blue.png")
            .AddFileToArchive("module/marker_gold.png", "marker_gold.png")
            .AddFileToArchive("module/marker_teal.png", "marker_teal.png")
            .AddFileToArchive("module/marker_pink.png", "marker_pink.png")
            // The probe's font rides the ARCHIVE (the Stage_33
            // font-in-archive constraint: the engine's font cache is static
            // and keyed by path, so an unbundled reference renders with the
            // theme default in a cold process and the leaked cached face in
            // a warm one).
            .AddFileToArchive("module/fonts/Ubuntu-Regular.ttf", "fonts/Ubuntu-Regular.ttf")
            .EnsureDllAccessible().ProcessArchive();
        return await AttachUiScene();
    }

    // One probe round-trip: emit the query, run one iteration, read the csv.
    private async Task<string> QueryAsync(int q) {
        RuntimeInterop.emitAction("probe", $"{{\"q\":{q}}}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        return Probe();
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_multi_hit_self_touching_and_free_query_it_should_report_the_sorted_deduped_id_list() {
        await MountModuleAsync();

        // q=1: the 60x60 query STRICTLY overlaps rock-a AND rock-b — the
        // exact, sorted, deduped list (rock-b's two overlapping areas
        // collapse to ONE id; the ghost geometrically overlaps this zone
        // too but is NOT a participant).
        var multi = await QueryAsync(1);
        GD.Print($"[Stage36 EntitiesInArea] q=1 entitiesProbe = \"{multi}\"");
        Assertions.AssertThat(multi).IsEqual("rock-a,rock-b");

        // q=2: the query IS the unit's own footprint — self-exclusion, and
        // nothing else reaches -> empty.
        var self = await QueryAsync(2);
        GD.Print($"[Stage36 EntitiesInArea] q=2 entitiesProbe = \"{self}\"");
        Assertions.AssertThat(self).IsEqual("");

        // q=3: the east edge exactly on the rocks' west face (x=124) —
        // TOUCHING is NOT overlap -> empty.
        var touch = await QueryAsync(3);
        GD.Print($"[Stage36 EntitiesInArea] q=3 entitiesProbe = \"{touch}\"");
        Assertions.AssertThat(touch).IsEqual("");

        // q=4: far clear of every participant -> empty.
        var free = await QueryAsync(4);
        GD.Print($"[Stage36 EntitiesInArea] q=4 entitiesProbe = \"{free}\"");
        Assertions.AssertThat(free).IsEqual("");

        // q=5: ONLY rock-b's second registered area overlaps — it
        // participates on its own (the q=1 dedup is only meaningful because
        // this area is real).
        var second = await QueryAsync(5);
        GD.Print($"[Stage36 EntitiesInArea] q=5 entitiesProbe = \"{second}\"");
        Assertions.AssertThat(second).IsEqual("rock-b");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_query_spanning_three_participants_it_should_report_the_exact_sorted_id_list() {
        var scene = await MountModuleAsync();

        // q=6: the 60x100 query (world 120..180 x -20..80) spans rock-a,
        // rock-b AND rock-c at once — the EXACT sorted list. rock-c is
        // created FIRST and listed FIRST in the participants filter, so
        // "rock-a,rock-b,rock-c" can ONLY be the id-ascending order.
        var triple = await QueryAsync(6);
        GD.Print($"[Stage36 EntitiesInArea] q=6 entitiesProbe = \"{triple}\"");
        Assertions.AssertThat(triple).IsEqual("rock-a,rock-b,rock-c");

        // The DECISIVE visual moment (the Stage_30..36 comparison flow):
        // the multi-hit q=6 query — the board crop carries the rendered
        // hit-list probe ("rock-a,rock-b,rock-c" — the exact sorted list)
        // over the board with ALL entity markers visible (the probe window
        // overlaps the board): the crop shows the list AND the scene
        // context. Refgen-on-missing; the second run must match
        // byte-identically.
        scene.AssertPanelThat("board")
            .ViewportIsSize(520, 240)
            .ViewportMatches("expected/triple-hit/board.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_two_entities_whose_own_areas_mutually_overlap_it_should_report_both_from_any_covering_query() {
        await MountModuleAsync();

        // q=7: the 38x40 query (world 190..228 x -40..0) covers BOTH the
        // mutually-overlapping pair rock-d (184..216 x -36..-4) and rock-e
        // (204..236 x -36..-4) -> both ids.
        var broad = await QueryAsync(7);
        GD.Print($"[Stage36 EntitiesInArea] q=7 entitiesProbe = \"{broad}\"");
        Assertions.AssertThat(broad).IsEqual("rock-d,rock-e");

        // q=8: the 8x20 query (world 206..214 x -30..-10) lies STRICTLY
        // inside their mutual overlap zone (204..216 x -36..-4) ALONE — and
        // STILL reports BOTH: the op checks each participant against the
        // QUERY, never pairwise (the AREAS' mutual overlap is invisible to
        // it; the id-ascending order is unaffected by it).
        var zone = await QueryAsync(8);
        GD.Print($"[Stage36 EntitiesInArea] q=8 entitiesProbe = \"{zone}\"");
        Assertions.AssertThat(zone).IsEqual("rock-d,rock-e");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_far_participant_and_a_non_participant_overlapping_the_query_it_should_report_only_the_near_participants() {
        await MountModuleAsync();

        // q=9: the 20x20 query (world 120..140 x 0..20) overlaps ONLY the
        // near participant rock-a among the PARTICIPANTS — the far
        // participant rock-far (4..36 x 29..61) is clear — while the
        // NON-participant ghost (94..126 x 14..46) geometrically overlaps
        // the query zone: the result contains ONLY the near participants;
        // the participant set is the SOLE source of reported ids.
        var near = await QueryAsync(9);
        GD.Print($"[Stage36 EntitiesInArea] q=9 entitiesProbe = \"{near}\"");
        Assertions.AssertThat(near).IsEqual("rock-a");
    }
}
