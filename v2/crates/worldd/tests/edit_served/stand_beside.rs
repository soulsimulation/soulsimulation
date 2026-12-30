//! #11884 in a served world, with the shipped body: one lies on the lawn for a good while, and whoever is sent into them
//! ends beside them, at the middle, the head and the feet alike; and gets on from there.
//! `cargo test -p worldd --test edit_served stand_beside -- --nocapture`.

use super::*;

#[test]
fn i11884_nobody_comes_to_stand_in_one_who_watches_the_stars() {
    beside_one_who("starsbeside", "eden:stargaze", [-570, 570]);
}

/// One face down has their feet where they stood, and lies all on one side of that.
#[test]
fn i11884_nobody_comes_to_stand_in_one_who_does_push_ups() {
    beside_one_who("pushbeside", "eden:push_ups", [0, 1_140]);
}

/// #12027: one who lay down by the ordinary act has no act running, only the posture it left them in.
#[test]
fn i12027_nobody_comes_to_stand_in_one_who_lay_down() {
    beside_one_who("downbeside", "eden:lie_down", [-570, 570]);
}

/// The room two standard bodies at rest keep, µm.
const ROOM: i64 = 2_000 * replica::kinds::sizes::Size::Standard.radius_mm();

/// #11992: two lie side by side, 0.8 m from one to the other, and a third is sent in between them: they end beside the two,
/// no nearer to the head or the feet of either than anybody stands to anybody.
#[test]
fn i11992_nobody_comes_to_stand_between_two_who_lie_side_by_side() {
    let (w, socket) = lawn_of("betweentwo", 3);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut to = |k: usize, at: Vec3| {
        hands[k].walk_to(w.ground, at);
        let got = socket_end(&mut hands[k].s);
        assert_eq!(got.kind, 1, "Soul {k} to {at:?}: {got:?}");
        body_at(&w, body_of(&w, w.souls[k]))
    };
    let lawn = v3(-37 * M, 0, 30 * M);
    let away = to(2, v3(lawn.x + 4 * M, 0, lawn.z + 3 * M));
    // Both come from the same side, so they lie the same way.
    for (k, z) in [(0, 0), (1, 800_000)] {
        to(k, v3(lawn.x - 3 * M, 0, lawn.z + z));
        to(k, v3(lawn.x, 0, lawn.z + z));
    }
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    for k in [0, 1] {
        let got = hands[k].act("eden:lie_down", bodies[k], BTreeMap::new());
        assert_eq!(got.kind, 1, "lies: {got:?}");
    }
    let lines = [0, 1].map(|k| {
        let lies = free_ground::pose_now(&w, bodies[k]);
        let ahead = lies.orientation.rotate(v3(570_000, 0, 0)).unwrap();
        let at = lies.position;
        [-1, 1].map(|s| v3(at.x + s * ahead.x, 0, at.z + s * ahead.z))
    });
    println!("#11992 | they lie from and to {lines:?}");
    let mut to = |at: Vec3| {
        hands[2].walk_to(w.ground, at);
        let got = socket_end(&mut hands[2].s);
        assert_eq!(got.kind, 1, "to {at:?}: {got:?}");
        body_at(&w, bodies[2])
    };
    let middle = |k: usize| {
        let [a, b] = [lines[0][k], lines[1][k]];
        v3((a.x + b.x) / 2, 0, (a.z + b.z) / 2)
    };
    let ([a, b], part) = ([middle(0), middle(1)], [0, 1, 2, 3, 4]);
    for k in part {
        let into = v3(a.x + (b.x - a.x) * k / 4, 0, a.z + (b.z - a.z) * k / 4);
        let ends = to(into);
        let off = lines.map(|[a, b]| sim::spots::to_segment(ends, a, b));
        println!("#11992 | sent to {into:?}, they end at {ends:?}, {off:?} um from the two");
        assert!(off.iter().all(|&d| d >= ROOM - 60_000), "in them: {off:?}");
        assert!(sim::spots::flat(ends, into) < 1_600_000, "beside them");
        to(away);
    }
}

/// Whoever lay, walked off and came back to the same spot stands there: another comes as near as to anybody who stands.
#[test]
fn i12027_who_got_up_and_came_back_lies_there_no_more() {
    let (w, socket) = lawn_of("upagain", 2);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let to = |hand: &mut Hand, at: Vec3| {
        hand.walk_to(w.ground, at);
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "to {at:?}: {got:?}");
    };
    let lawn = v3(-37 * M, 0, 30 * M);
    to(&mut hands[0], lawn);
    to(&mut hands[1], v3(lawn.x + 4 * M, 0, lawn.z + 3 * M));
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    let got = hands[0].act("eden:lie_down", bodies[0], BTreeMap::new());
    assert_eq!(got.kind, 1, "lies: {got:?}");
    let lay = body_at(&w, bodies[0]);
    to(&mut hands[0], v3(lay.x - 3 * M, 0, lay.z));
    to(&mut hands[0], lay);
    let stands = free_ground::pose_now(&w, bodies[0]);
    let by = sim::spots::flat(stands.position, lay);
    assert!(by < 200_000, "back where they lay: {stands:?}");
    let ahead = stands.orientation.rotate(v3(570_000, 0, 0)).unwrap();
    let before = v3(stands.position.x + ahead.x, 0, stands.position.z + ahead.z);
    to(&mut hands[1], before);
    let ends = body_at(&w, bodies[1]);
    println!(
        "#12027 | who lay at {lay:?} stands there: {stands:?}; another, sent to {before:?}, is at {ends:?}"
    );
    let said = walk_end(&w, bodies[1]);
    assert_ne!(said.as_deref(), Some(answers::DONE_SHORT), "at {ends:?}");
    let off = sim::spots::flat(ends, before);
    assert!(off < 100_000, "right before them: {ends:?}");
}

/// The test world with the shipped body and two Souls by its lawn, and the socket to serve it at.
pub(super) fn lawn_of(tag: &str, souls: u64) -> (Seeded, PathBuf) {
    let d = scratch(tag);
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, souls, (-40, 30), Some(&entries));
    (w, d.join("s"))
}

/// `verb` is what they do, who lie from `ends[0]` to `ends[1]` mm along the way they face.
fn beside_one_who(tag: &str, verb: &str, [from, till]: [i64; 2]) {
    let (w, socket) = lawn_of(tag, 2);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let lawn = v3(-37 * M, 0, 30 * M);
    let mut to = |k: usize, at: Vec3| {
        hands[k].walk_to(w.ground, at);
        let got = socket_end(&mut hands[k].s);
        let ends = body_at(&w, body_of(&w, w.souls[k]));
        println!(
            "#11884 | Soul {k} to {at:?}: {} {}, at {ends:?}",
            got.kind, got.reason
        );
        assert_eq!(got.kind, 1, "{got:?}");
        ends
    };
    to(0, lawn);
    let away = to(1, v3(lawn.x + 4 * M, 0, lawn.z + 3 * M));
    let me = body_of(&w, w.souls[0]);
    // They are at it for the whole of the row.
    hands[0].send(verb, me, BTreeMap::new());
    let mut to = |k: usize, at: Vec3| {
        hands[k].walk_to(w.ground, at);
        let got = socket_end(&mut hands[k].s);
        let ends = body_at(&w, body_of(&w, w.souls[k]));
        println!(
            "#11884 | past them, to {at:?}: {} {}, at {ends:?}",
            got.kind, got.reason
        );
        assert_eq!(got.kind, 1, "{got:?}");
        ends
    };
    // The world gets them down first.
    to(1, v3(away.x - M, 0, away.z));
    // Which way they lie, now that they do.
    let (at, ahead) = {
        let mut turn = None;
        for p in logged_all(&w) {
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if b == me {
                        turn = Some(pose);
                    }
                }
            }
        }
        let lies = turn.expect("a body row");
        println!("#11884 | they lie at {lies:?}");
        let ahead = lies.orientation.rotate(v3(M, 0, 0)).unwrap();
        (lies.position, ahead)
    };
    let along = |mm: i64| v3(at.x + ahead.x * mm / 1000, 0, at.z + ahead.z * mm / 1000);
    for mm in [from, (from + till) / 2, till, till - 270] {
        let ends = to(1, along(mm));
        let gap = sim::spots::to_segment(ends, along(from), along(till));
        assert!(gap >= ROOM - 60_000, "{gap} µm from who lies");
        assert!(
            sim::spots::flat(ends, along(mm)) < M,
            "beside them: {ends:?}"
        );
        let said = walk_end(&w, body_of(&w, w.souls[1]));
        assert_eq!(said.as_deref(), Some(answers::DONE_SHORT), "it says so");
        let back = to(1, away);
        assert!(sim::spots::flat(back, away) < 100_000, "and on from there");
    }
    // Who walks past goes round them: across them at five places along the line they take, and back.
    let side = v3(-ahead.z, 0, ahead.x);
    let beyond = |mm: i64, by: i64| {
        let p = along(mm);
        v3(p.x + side.x * by / 1000, 0, p.z + side.z * by / 1000)
    };
    let mut over = Vec::new();
    for part in 0..5 {
        let mm = from + (till - from) * part / 4;
        for by in [2_500, -2_500] {
            to(1, beyond(mm, -by));
            let since = logged_all(&w).len();
            to(1, beyond(mm, by));
            let walker = body_of(&w, w.souls[1]);
            let mut least = i64::MAX;
            for p in logged_all(&w).iter().skip(since) {
                if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                    for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                        if b == walker {
                            let gap =
                                sim::spots::to_segment(pose.position, along(from), along(till));
                            least = least.min(gap / 1000);
                        }
                    }
                }
            }
            println!("#11884 | past them at {mm} mm, to {by}: nearest {least} mm");
            if least < 250 {
                over.push((mm, by, least));
            }
        }
    }
    assert!(over.is_empty(), "went over them: {over:?}");
}
