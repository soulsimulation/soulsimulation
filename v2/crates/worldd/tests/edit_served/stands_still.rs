//! A joined build always gets done: whatever holds a step up, after a minute the world does it. Up and down, with too few
//! hands, with people and things in the way, over a restart.
use super::member_bay::pinned;
use super::member_storeys::lies;
use super::parts_anywhere::{
    At, Beside, Came, Crew, FORCED, PLANS, SHADE, USUAL, goes_up_beside, somewhere,
};
use replica::rules::json::Value as J;
use std::path::Path;

/// How often the world did a step.
fn forced(came: &Came) -> usize {
    came.told.get(FORCED).copied().unwrap_or_default()
}

fn done(came: &Came) {
    assert_eq!(came.set, came.of, "{came:?}");
    eprintln!(
        "ROW {} of {} after {} s, longest {} s, {} by the world",
        came.set,
        came.of,
        came.after,
        came.longest,
        forced(came)
    );
}

/// Where a check of a part takes long, nothing is given up for it: two storeys of two bays go up in a large world and come
/// down again, on the machine's own clock (#9242).
#[test]
#[ignore = "by hand: --release (a debug build reads a large ground over and over to check itself) and a large world's exported facts (LARGE_FACTS, and LARGE_AT: a flat clear yard in it, \"x,z\" m); up to 2 hours"]
fn two_storeys_go_up_and_come_down_in_a_large_world() {
    let facts = std::fs::read_to_string(std::env::var("LARGE_FACTS").unwrap()).unwrap();
    let at = std::env::var("LARGE_AT").unwrap();
    let (x, z) = at.split_once(',').unwrap();
    let large = Some((facts, (x.parse().unwrap(), z.parse().unwrap())));
    let plan = PLANS[2];
    let crew = Crew::of(vec![USUAL; 6]);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let lay: Vec<_> = slots.iter().map(|(l, _)| (l.clone(), lies(l))).collect();
    let up = Beside {
        large: large.clone(),
        ..Beside::default()
    };
    let down = Beside {
        down: true,
        large,
        ..Beside::default()
    };
    std::thread::scope(|s| {
        let up = s.spawn(|| goes_up_beside("large-up", plan, &lay, &crew, &up, usize::MAX));
        let down = s.spawn(|| goes_up_beside("large-down", plan, &[], &crew, &down, usize::MAX));
        done(&up.join().unwrap());
        done(&down.join().unwrap());
    });
}

/// One member alone lifts nothing: two storeys of two bays go up all the same.
#[test]
fn two_storeys_go_up_round_one_who_cannot_lift() {
    let plan = PLANS[2];
    let crew = Crew::of(vec![USUAL]);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let lay: Vec<_> = slots.iter().map(|(l, _)| (l.clone(), lies(l))).collect();
    let came = goes_up_beside(
        "still-up",
        plan,
        &lay,
        &crew,
        &Beside::default(),
        usize::MAX,
    );
    done(&came);
    assert!(forced(&came) >= came.of, "{came:?}");
}

/// And come down again.
#[test]
fn two_storeys_come_down_round_one_who_cannot_lift() {
    let crew = Crew::of(vec![USUAL]);
    let down = Beside {
        down: true,
        ..Beside::default()
    };
    let came = goes_up_beside("still-down", PLANS[2], &[], &crew, &down, usize::MAX);
    done(&came);
    assert!(forced(&came) >= came.of, "{came:?}");
}

/// Three strangers stand where the deck goes for good, and stools stand all about, that nobody takes away.
#[test]
fn a_deck_goes_up_where_people_and_stools_stand_for_good() {
    let plan = PLANS[1];
    let crew = Crew::of(vec![USUAL; 4]);
    // Close about the frames, open to the west: the strangers come in there.
    let stools = [
        (1_500, -1_400),
        (1_500, -700),
        (1_500, 0),
        (1_500, 700),
        (1_500, 1_400),
        (-1_500, -1_400),
        (-1_500, 1_400),
        (1_000, -1_750),
        (1_000, 1_750),
        (-1_000, -1_750),
        (-1_000, 1_750),
    ]
    .map(|(x, z)| ("eden:stool", (x, z, 0)));
    let beside = Beside {
        things: stools.to_vec(),
        souls: vec![(0, 1_448), (0, -1_448), (0, 0)],
        ..Beside::default()
    };
    let lay = somewhere(plan, 5);
    let came = goes_up_beside("still-pen", plan, &lay, &crew, &beside, usize::MAX);
    done(&came);
    // The crew goes on between two tries of the world: who is in there at the second is led out from the beginning.
    assert_eq!(came.unwarned, 0, "moved without a word before: {came:?}");
}

/// One who sits in there and takes the seat again each time is out of it all the same when the part goes in, also where
/// the crew goes on between two tries of the world.
#[test]
fn nobody_who_sits_down_again_is_shut_in() {
    let plan = PLANS[1];
    let crew = Crew::of(vec![USUAL; 4]);
    // The first is the seat, inside; the others stand close about the frames, open to the west.
    let stools = [
        (300, 0),
        (1_500, -1_400),
        (1_500, -700),
        (1_500, 0),
        (1_500, 700),
        (1_500, 1_400),
        (-1_500, -1_400),
        (-1_500, 1_400),
        (1_000, -1_750),
        (1_000, 1_750),
        (-1_000, -1_750),
        (-1_000, 1_750),
    ]
    .map(|(x, z)| ("eden:stool", (x, z, 0)));
    let beside = Beside {
        things: stools.to_vec(),
        souls: vec![(-3_000, -4_000), (0, 1_448), (0, -1_448)],
        at: At::Sits,
        insists: true,
        until: Some(330),
        ..Beside::default()
    };
    let lay = somewhere(plan, 5);
    done(&goes_up_beside(
        "still-sits-again",
        plan,
        &lay,
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// Who stands inside what the world puts up is led out of it first (#9142): a storey's frames and beams close round
/// where two stand, and a minute and a bit later both walk away over open ground.
#[test]
fn nobody_is_shut_in_by_what_the_world_puts_up() {
    let plan = PLANS[2];
    let beside = Beside {
        souls: vec![(0, 1_448), (0, -1_448)],
        until: Some(75),
        ..Beside::default()
    };
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let lay: Vec<_> = slots.iter().map(|(l, _)| (l.clone(), lies(l))).collect();
    let crew = Crew::of(vec![USUAL]);
    let came = goes_up_beside("still-shut", plan, &lay, &crew, &beside, 12);
    assert!(came.set >= 12 && forced(&came) >= 6, "{came:?}");
}

/// The stools of a ring whose one gap is where a leg of the shade's first bent comes to stand.
const RING: [(i64, i64); 7] = [
    (-146, -1_680),
    (480, -1_310),
    (660, -606),
    (290, 20),
    (-414, 200),
    (-1_040, -170),
    (-1_220, -874),
];
/// The middle of it.
const INSIDE: (i64, i64) = (-280, -740);

/// Who is `beside` a timber shade that the world puts up, among `stools` round them, walks away afterwards.
fn leaves_the_shade(tag: &str, stools: &[(i64, i64)], beside: Beside<'_>) {
    let things = stools.iter().map(|(x, z)| ("eden:stool", (*x, *z, 0)));
    let beside = Beside {
        things: things.collect(),
        until: Some(100),
        ..beside
    };
    let lay = somewhere(SHADE, 5);
    let crew = Crew::of(vec![USUAL]);
    done(&goes_up_beside(
        tag,
        SHADE,
        &lay,
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// So with a timber shade, for one who stands there, one at something of their own, and one who goes back in each time.
#[test]
fn nobody_is_shut_in_by_a_shade_the_world_puts_up() {
    for (tag, at, back) in [
        ("still-ring", At::Nothing, false),
        ("still-ring-yoga", At::Yoga, false),
        ("still-ring-back", At::Nothing, true),
    ] {
        let beside = Beside {
            souls: vec![INSIDE],
            at,
            back,
            ..Beside::default()
        };
        leaves_the_shade(tag, &RING, beside);
    }
}

/// Who sits on a stool in there gets up and goes out first.
#[test]
fn nobody_who_sits_is_shut_in() {
    let mut stools = vec![(-180, -600)];
    stools.extend(RING);
    let beside = Beside {
        souls: vec![(-3_000, -4_000)],
        at: At::Sits,
        ..Beside::default()
    };
    leaves_the_shade("still-ring-sits", &stools, beside);
}

/// The way out goes round a corner: it is walked as any way is.
#[test]
fn nobody_is_shut_in_round_a_corner() {
    let stools = [
        (-1_220, -874),
        (-817, -338),
        (-414, 200),
        (-11, 737),
        (525, 334),
        (1_062, -68),
        (1_600, -472),
        (2_137, -874),
        (2_673, -1_277),
        (2_271, -1_814),
        (1_868, -2_351),
        (-146, -1_680),
        (256, -1_143),
        (794, -1_546),
        (1_331, -1_949),
    ];
    let beside = Beside {
        souls: vec![(1_734, -1_411)],
        ..Beside::default()
    };
    leaves_the_shade("still-corner", &stools, beside);
}

/// Two hand in hand, and five at once, inside what the world puts up.
#[test]
fn nobody_of_several_is_shut_in() {
    let plan = PLANS[2];
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let lay: Vec<_> = slots.iter().map(|(l, _)| (l.clone(), lies(l))).collect();
    let five = vec![
        (0, 1_448),
        (0, -1_448),
        (700, 1_448),
        (-700, -1_448),
        (0, 0),
    ];
    for (tag, at, souls) in [
        (
            "still-hands",
            At::HandInHand,
            vec![(-300, -1_448), (400, -1_448)],
        ),
        ("still-five", At::Nothing, five),
    ] {
        let beside = Beside {
            souls,
            at,
            until: Some(100),
            ..Beside::default()
        };
        let crew = Crew::of(vec![USUAL]);
        let came = goes_up_beside(tag, plan, &lay, &crew, &beside, 12);
        assert!(came.set >= 12 && forced(&came) >= 6, "{came:?}");
    }
}

/// Four who can carry stand inside from the start, and take part: what they hold goes in round them, and each walks away
/// from it when all of it stands.
#[test]
fn nobody_who_carries_is_shut_in() {
    let plan = PLANS[2];
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entry = pinned(&kinds.join(format!("{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let lay: Vec<_> = slots.iter().map(|(l, _)| (l.clone(), lies(l))).collect();
    let crew = Crew {
        from: vec![(0, 1_448), (0, -1_448), (700, 1_448), (-700, -1_448)],
        ..Crew::of(vec![USUAL; 4])
    };
    let beside = Beside {
        walk_off: true,
        ..Beside::default()
    };
    let came = goes_up_beside("still-carry", plan, &lay, &crew, &beside, usize::MAX);
    done(&came);
    assert!(came.lifted > 0 && forced(&came) > 0, "{came:?}");
}

/// A deck comes down with a stranger on the ground under it.
#[test]
fn a_deck_comes_down_with_somebody_under_it() {
    let crew = Crew::of(vec![USUAL; 4]);
    let beside = Beside {
        souls: vec![(0, 0)],
        down: true,
        ..Beside::default()
    };
    done(&goes_up_beside(
        "still-under",
        PLANS[1],
        &[],
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// Two lie where a deck's frames go, and stay lying: it goes up.
#[test]
fn a_deck_goes_up_where_two_lie() {
    let plan = PLANS[1];
    let crew = Crew::of(vec![USUAL; 4]);
    let beside = Beside {
        souls: vec![(0, 1_448), (0, -1_448)],
        lie: true,
        ..Beside::default()
    };
    let lay = somewhere(plan, 5);
    done(&goes_up_beside(
        "still-lie",
        plan,
        &lay,
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// It comes down with one who lies on the ground under it.
#[test]
fn a_deck_comes_down_over_one_who_lies_under_it() {
    comes_down_over("still-lie-under", USUAL);
}

/// And with a shorter one: a sheet of it is longer than they are between the middles of head and feet, and still too
/// short for them (#11864).
#[test]
fn a_deck_comes_down_over_a_shorter_one_who_lies_under_it() {
    comes_down_over("still-lie-under-short", 1_650);
}

fn comes_down_over(tag: &str, tall: i64) {
    let crew = Crew::of(vec![USUAL]);
    let beside = Beside {
        souls: vec![(0, 0)],
        lie: true,
        tall: Some(tall),
        down: true,
        ..Beside::default()
    };
    done(&goes_up_beside(
        tag,
        PLANS[1],
        &[],
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// Both sheets of a deck have somebody on them who never moves: they are carried off, and the deck goes up.
#[test]
fn a_deck_goes_up_whose_sheets_somebody_stands_on() {
    let plan = PLANS[1];
    let mut lay = somewhere(plan, 5);
    let mut on = Vec::new();
    for (label, at) in &mut lay {
        if label.starts_with("sheet") {
            // Out of the others' way, and with nothing about them.
            *at = (9_500, 3_000 * on.len() as i64, 0);
            on.push((at.0, at.1));
        }
    }
    assert_eq!(on.len(), 2);
    let beside = Beside {
        souls: on,
        ..Beside::default()
    };
    let crew = Crew::of(vec![USUAL]);
    done(&goes_up_beside(
        "still-sheets",
        plan,
        &lay,
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// The first of three leaves in the middle of it: the others finish.
#[test]
fn a_shade_goes_up_when_one_leaves_in_the_middle() {
    let crew = Crew::of(vec![USUAL; 3]);
    let beside = Beside {
        leaves_at: Some(1),
        ..Beside::default()
    };
    let lay = somewhere(SHADE, 2);
    done(&goes_up_beside(
        "still-left",
        SHADE,
        &lay,
        &crew,
        &beside,
        usize::MAX,
    ));
}

/// The world ends and starts again between two steps that it did itself: it has what it had, and goes on.
#[test]
fn a_build_that_stands_still_goes_on_after_a_restart() {
    let plan = PLANS[1];
    let crew = Crew::of(vec![USUAL]);
    for down in [false, true] {
        let beside = Beside {
            down,
            again_at: Some(4),
            ..Beside::default()
        };
        let (tag, lay) = match down {
            true => ("still-again-down", Vec::new()),
            false => ("still-again-up", somewhere(plan, 7)),
        };
        let came = goes_up_beside(tag, plan, &lay, &crew, &beside, usize::MAX);
        assert!(came.set > 4, "{came:?}");
    }
}
