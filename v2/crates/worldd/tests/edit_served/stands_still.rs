//! A joined build always gets done: whatever holds a step up, after a minute the world does it. Up and down, with too few
//! hands, with people and things in the way, over a restart.
use super::member_bay::pinned;
use super::member_storeys::lies;
use super::parts_anywhere::{
    Beside, Came, Crew, FORCED, PLANS, SHADE, USUAL, goes_up_beside, somewhere,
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
    done(&goes_up_beside(
        "still-pen",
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

/// So with a timber shade: the one way out of a ring of stools goes where a leg of its first bent comes to stand.
#[test]
fn nobody_is_shut_in_by_a_shade_the_world_puts_up() {
    let stools = [
        (-146, -1_680),
        (480, -1_310),
        (660, -606),
        (290, 20),
        (-414, 200),
        (-1_040, -170),
        (-1_220, -874),
    ]
    .map(|(x, z)| ("eden:stool", (x, z, 0)));
    let beside = Beside {
        things: stools.to_vec(),
        souls: vec![(-280, -740)],
        until: Some(75),
        ..Beside::default()
    };
    let lay = somewhere(SHADE, 5);
    let crew = Crew::of(vec![USUAL]);
    let came = goes_up_beside("still-ring", SHADE, &lay, &crew, &beside, usize::MAX);
    done(&came);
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
