//! #11485: whatever stops a joined build with a part in its crew's hands, the build finds a way out by itself. The stop
//! is forced here (`WORLDD_TEST_STOPS`: every step of a crew that holds the part of that place is refused), so that
//! these rows hold for any stop, those that nobody has met yet too.
use super::member_bay::{pinned, staging};
use super::parts_anywhere::{Came, Crew, Lies, PLANS, Plan, SHADE, USUAL, goes_up};
use super::*;
use replica::rules::json::Value as J;

/// The timber shade, its parts round it with room to walk between them.
fn shade() -> (Plan, Vec<(String, Lies)>) {
    let lay = [
        ("bent_a", (-3_600, -1_500, 0)),
        ("bent_b", (3_600, 1_500, 0)),
        ("rail_l", (-3_400, 1_500, 0)),
        ("rail_r", (3_400, -1_500, 0)),
        ("cloth", (0, 5_500, 0)),
    ];
    (
        SHADE,
        lay.map(|(label, at)| (label.to_owned(), at)).to_vec(),
    )
}

/// A deck of one bay, its parts as a tidy crew stages them.
fn deck() -> (Plan, Vec<(String, Lies)>) {
    let plan = PLANS[1];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let entry = pinned(
        &root.join(format!("content/kinds/{}.json", plan.file)),
        plan.hash,
    );
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let rows = staging(slots, &root, true).into_iter();
    (
        plan,
        rows.map(|(label, dx, dz, yaw)| (label, (dx, dz, yaw)))
            .collect(),
    )
}

/// Five builders at `what`, with these switches.
fn built(
    tag: &str,
    (plan, lay): (Plan, Vec<(String, Lies)>),
    env: &[(&'static str, &'static str)],
) -> Came {
    let mut crew = Crew::of(vec![USUAL; 5]);
    crew.env = env.to_vec();
    let came = goes_up(tag, plan, &lay, &crew, usize::MAX);
    eprintln!("{tag}: {came:?}");
    came
}

/// How often the build found a way out.
fn acts(came: &Came) -> usize {
    came.told.get("member.backs-out").copied().unwrap_or(0)
}

/// The first lift of a rail or a beam is stopped for good: the crew carries it off, sets it down, and the whole goes up,
/// with that part too.
#[test]
fn i11485_a_build_stopped_for_good_sets_its_part_down_and_goes_on() {
    for (tag, what, stops) in [("out-shade", shade(), "3:1"), ("out-deck", deck(), "3:1")] {
        let came = built(tag, what, &[("WORLDD_TEST_STOPS", stops)]);
        assert_eq!(came.set, came.of, "{tag}: {came:?}");
        assert!((1..=3).contains(&acts(&came)), "{tag}: {came:?}");
        assert!(came.longest <= 200, "{tag}: {came:?}");
    }
}

/// With nothing in the way the same two go up, and never need it.
#[test]
fn i11485_a_tidy_build_never_needs_a_way_out() {
    for (tag, what) in [("tidy-shade", shade()), ("tidy-deck", deck())] {
        let came = built(tag, what, &[]);
        assert_eq!((came.set, acts(&came)), (came.of, 0), "{tag}: {came:?}");
    }
}

/// A place that fails twice, each time with another of its like parts: the build backs out each time, and then fills it.
#[test]
fn i11485_a_place_that_fails_again_is_backed_out_of_again() {
    let came = built("out-again", deck(), &[("WORLDD_TEST_STOPS", "3:2")]);
    assert_eq!((came.set, acts(&came)), (came.of, 2), "{came:?}");
}

/// With no ground to set it down on, the build says that once, in plain words, and nobody lets go of the part.
#[test]
fn i11485_with_nowhere_to_set_it_down_the_build_says_so_once() {
    let env = [("WORLDD_TEST_STOPS", "3:99"), ("WORLDD_TEST_NO_ASIDE", "1")];
    let came = built("out-nowhere", deck(), &env);
    assert!(came.set < 5, "{came:?}");
    assert!((1..=2).contains(&acts(&came)), "{came:?}");
    assert!(came.says.contains("no place was found"), "{came:?}");
}

/// Trial: so many shades at once, each with five of its own, all stopped at their first rail.
#[test]
#[ignore]
fn i11485_many() {
    let n: usize = std::env::var("BUILDS").unwrap().parse().unwrap();
    let tag = std::env::var("TAG").unwrap();
    let (plan, lay) = shade();
    let d = scratch(&tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry", "body", "seating"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap().flatten() {
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, 5 * n as u64, (x / 1000 - 4, z / 1000 - 7), Some(&entries));
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked_env(&w, &socket, &[("WORLDD_TEST_STOPS", "3:999")]);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    // Sites 16 m apart, six in a row, the rows going south.
    let at = |k: usize| (x + (k % 6) as i64 * 16_000, z - (k / 6) as i64 * 16_000);
    let mut sites = Vec::new();
    for k in 0..n {
        let (x, z) = at(k);
        let loose = |kind: &str, (dx, dz, yaw): Lies, n: usize| {
            let mut op = on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
            let Op::Place { name, at, .. } = &mut op else { unreachable!() };
            *name = n as u64;
            at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
            op
        };
        let mut ops = vec![loose(entry.get("kind").and_then(J::str).unwrap(), (0, 0, 0), 1)];
        for (label, lies) in &lay {
            let (_, slot) = slots.iter().find(|(l, _)| l == label).unwrap();
            ops.push(loose(super::member_bay::slot_kind(slot), *lies, ops.len() + 1));
        }
        let ids = super::member_bay::edit_from(&w, &socket, author, k as u64 + 1, &ops, false);
        sites.push(ids[&1]);
    }
    let from = [(-3_000, -7_000), (-3_500, -6_130), (-4_500, -6_130), (-5_000, -7_000), (-4_500, -7_870)];
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let spot = |k: usize| {
        let ((x, z), (dx, dz)) = (at(k / 5), from[k % 5]);
        v3((x + dx) * 1000, 0, (z + dz) * 1000)
    };
    // The farthest first, so that nobody who stands has to make way.
    for (k, h) in hands.iter_mut().enumerate().rev() {
        h.walk_to(w.ground, spot(k));
        let got = socket_end(&mut h.s);
        if got.kind != 1 {
            println!("LATE Soul {k}: {}", got.reason);
        }
    }
    let pin = pinned_activity(&w, "mars:carry_activity");
    let mut joined = 0;
    for (k, site) in sites.iter().enumerate() {
        for i in 5 * k..5 * k + 5 {
            hands[i].walk_to(w.ground, spot(i));
            socket_end(&mut hands[i].s);
        }
        let got = hands[5 * k].act("activity:propose", *site, BTreeMap::from([(1, pin.clone())]));
        assert_eq!(got.kind, 1, "build {k}: {got:?}");
        let build = created_by(&w, &got.entries, "mars:carry_activity@");
        for i in 5 * k..5 * k + 5 {
            for _ in 0..4 {
                let got = hands[i].act("activity:join", build, BTreeMap::new());
                if got.kind == 1 {
                    joined += 1;
                    break;
                }
                println!("AGAIN Soul {i}: {} {}", got.reason, got.detail);
                hands[i].walk_to(w.ground, spot(i));
                socket_end(&mut hands[i].s);
            }
        }
    }
    println!("JOINED {joined} of {}", hands.len());
    assert!(joined * 10 >= hands.len() * 9);
    pass(&w, Duration::from_secs(300));
    drop(server);
    println!("MANY {n} ran");
}
