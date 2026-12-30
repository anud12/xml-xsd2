using Godot;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_36.AreaQuery.FastPathCondition;

/// <summary>
/// Stage_36 — the decision-10 FAST area query (`overlapsAny`): the
/// strict-INTERIOR overlap CONDITION of the unit's query area (entity-local,
/// translated by its LIVE x/y) with ANY registered area of ANY participant
/// (the world union), EXCLUDING the unit's own areas. AABB broad phase + SAT
/// first-hit; short-circuits on the first hit; never computes an
/// intersection polygon. Touching (edge/point) is NOT overlap (the
/// `area::polys_overlap` strict-interior semantics). The probe (the
/// instrumented-eval idiom — an effect writing the condition to the number
/// map) pins the six outcomes:
///   q=1  60x60 centred (world 70..130 x -30..30) — STRICTLY overlaps
///        rock-a (124..156 x -16..16) -> 1 (the ghost ALSO overlaps this
///        zone but registers nothing)
///   q=2  east edge exactly on rock-a's west face (x=124) — TOUCHING -> 0
///        (the ghost's shape DOES strictly overlap this zone — the
///        participant set excludes it)
///   q=3  far clear of every participant — free -> 0
///   q=4  MULTIPLE-PARTICIPANT HIT: the 60x120 query (world 70..130 x
///        -30..90) STRICTLY overlaps rock-a AND rock-b at once — a single
///        bool, but the scan covers the union -> 1
///   q=5  GHOST-ONLY OVERLAP: the 28x24 query (world 94..122 x 18..42)
///        whose ONLY geometric overlap is the NON-participant ghost
///        (94..126 x 14..46) -> 0 — the fast path honors the participant
///        set
///   q=6  FAR-PARTICIPANT-ONLY HIT: the 20x20 query (world 10..30 x 35..55)
///        hits rock-far (4..36 x 29..61) ALONE -> 1 — the union includes
///        EVERY participant; far from a query, a far participant changes
///        nothing (q=1..q=5 are unaffected by rock-far)
/// Geometry mirrors the cargo pin
/// `collision_area_query_ops_read_from_the_view`.
///
/// VIEWPORT PIN (the Stage_30..36 convention): the condition outcome
/// RENDERS through a slot-bound text probe (the Stage_33 dispatch-probe
/// idiom — a field bound to the unit's `anyHit` number-map key, large
/// glyphs). The DECISIVE moment is the GHOST-ONLY query q=5 -> "0": the
/// probe window overlaps the board, so the single board crop carries BOTH
/// the probe mark "0" AND the ghost marker visibly overlapping the board —
/// the exclusion is the visual story (`expected/ghost-only/board.png`).
/// </summary>
[TestSuite]
public partial class TestClass : Steps {
    // One probe round-trip: emit the query, run one iteration, read the flag.
    private async Task<string> HitAsync(int q) {
        RuntimeInterop.emitAction("probe", $"{{\"q\":{q}}}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        return RuntimeInterop.GetEntityNumberMapValue("unit", "anyHit");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_queries_overlapping_touching_free_multi_hit_and_ghost_only_it_should_report_the_fast_condition() {
        CleanupArchive();
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/view_backdrop.png", "view_backdrop.png")
            .AddFileToArchive("module/view_board.png", "view_board.png")
            .AddFileToArchive("module/marker_red.png", "marker_red.png")
            .AddFileToArchive("module/marker_amber.png", "marker_amber.png")
            .AddFileToArchive("module/marker_purple.png", "marker_purple.png")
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

        // q=1: the 60x60 query STRICTLY overlaps rock-a (the ghost overlaps
        // the zone too but is NOT a participant).
        var overlap = await HitAsync(1);
        GD.Print($"[Stage36 FastPathCondition] q=1 anyHit = {overlap}");
        Assertions.AssertThat(overlap).IsEqual("1");

        // q=2: the east edge exactly on rock-a's west face (x=124) —
        // TOUCHING is NOT overlap (and the ghost's strict overlap of the
        // zone registers nothing — the participant set is the sole source).
        var touch = await HitAsync(2);
        GD.Print($"[Stage36 FastPathCondition] q=2 anyHit = {touch}");
        Assertions.AssertThat(touch).IsEqual("0");

        // q=3: far clear of every participant — free.
        var free = await HitAsync(3);
        GD.Print($"[Stage36 FastPathCondition] q=3 anyHit = {free}");
        Assertions.AssertThat(free).IsEqual("0");

        // q=4: the 60x120 query STRICTLY overlaps rock-a AND rock-b at once
        // — a single bool, but the scan covers the union of participants.
        var multi = await HitAsync(4);
        GD.Print($"[Stage36 FastPathCondition] q=4 anyHit = {multi}");
        Assertions.AssertThat(multi).IsEqual("1");

        // q=5: the ONLY geometric overlap is the NON-participant ghost —
        // the fast path honors the participant set -> free.
        var ghostOnly = await HitAsync(5);
        GD.Print($"[Stage36 FastPathCondition] q=5 anyHit = {ghostOnly}");
        Assertions.AssertThat(ghostOnly).IsEqual("0");

        // The DECISIVE visual moment (the Stage_29 comparison flow): the
        // ghost-only q=5 query — the board crop carries BOTH the rendered
        // condition probe ("0" — the fast path excluded the ghost's
        // geometric overlap) AND the ghost marker visibly overlapping the
        // board (the probe window overlaps the board). Refgen-on-missing;
        // the second run must match byte-identically.
        scene.AssertPanelThat("board")
            .ViewportIsSize(520, 240)
            .ViewportMatches("expected/ghost-only/board.png");

        // q=6: the query hits the FAR participant rock-far ALONE — the
        // union includes EVERY participant (and rock-far is far from
        // q=1..q=5, which are unchanged by its presence).
        var far = await HitAsync(6);
        GD.Print($"[Stage36 FastPathCondition] q=6 anyHit = {far}");
        Assertions.AssertThat(far).IsEqual("1");
    }
}
