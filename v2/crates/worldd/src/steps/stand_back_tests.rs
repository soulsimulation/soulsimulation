use super::*;
use replica::kinds::sizes::Build;
use replica::pose::Frame;

fn id(n: u64) -> Id {
    Id::new(replica::ids::Scope([9; 16]), n).unwrap()
}

fn at(x: i64, z: i64) -> Vec3 {
    Vec3::new(x * 1000, 0, 30_000_000 + z * 1000)
}

/// Bodies 1, 2, … at `feet` (mm) on open ground, and that ground.
fn standing(feet: &[(i64, i64)]) -> (Controller, sim::walk::town::Town, Id) {
    let (town, ground) = crate::testbodies::town().unwrap();
    let mut c = Controller::new();
    for (n, &(x, z)) in (1..).zip(feet) {
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let on = &town.surfaces[&ground];
        let body = on
            .place_built(id(n), frame, at(x, z), Quat::IDENTITY, Build::STANDARD)
            .unwrap();
        let family = replica::bodies::Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![],
        };
        c.add_built(family, body, Build::STANDARD).unwrap();
    }
    (c, town, ground)
}

/// #9142: who stands nearer somebody than they keep apart walks straight away from them, to where there is room, and
/// no nearer on the way; one with room keeps it.
#[test]
fn i9142_one_who_stands_too_near_may_walk_away() {
    let (room, other) = (560_000, at(0, 0));
    let bars = |from, to| bars(from, to, other, room);
    assert!(!bars(at(512, 0), at(762, 0)), "straight away");
    assert!(
        !bars(at(512, 0), at(512, 250)),
        "beside, to where there is room"
    );
    assert!(bars(at(512, 0), at(530, 0)), "still too near");
    assert!(bars(at(512, 0), at(262, 0)), "nearer");
    assert!(bars(at(512, 0), at(-762, 0)), "through");
    assert!(
        bars(at(800, 0), at(-800, 0)),
        "with room it doesn't go through"
    );
    assert!(!bars(at(800, 0), at(1050, 0)) && !bars(at(800, 0), at(800, 250)));
}

/// #6499: two who stand almost in each other beside what they built step clear of it and of each other and of the
/// two who stand clear already, who stay where they are.
#[test]
fn i6499_those_who_built_it_stand_clear_of_it_and_of_each_other() {
    let feet = [(1264, 607), (1105, 5), (1022, 2860), (1022, -2860)];
    let (c, town, ground) = standing(&feet);
    let ways: Vec<Way> = [-607, 0, 607]
        .map(|z| ([at(-914, z), at(914, z)], STEP_CLEAR_WORK))
        .to_vec();
    let who = [1, 2, 3, 4].map(id);
    let from = who.map(|b| (b, c.body(b).unwrap().pose.position));
    let to = stand_apart(&c, &town, ground, ways.clone(), &from);
    let places: Vec<Vec3> = who.iter().map(|b| to[b]).collect();
    for (i, p) in places.iter().enumerate() {
        assert!(
            ways.iter().all(|(w, by)| off_way(*p, *w) >= *by),
            "{places:?}"
        );
        for q in &places[..i] {
            assert!(apart(*p, *q) >= STAND_APART, "{places:?}");
        }
    }
    assert_eq!(places[2..], [at(1022, 2860), at(1022, -2860)]);
    assert!(places[0] != at(1264, 607) && places[1] != at(1105, 5));
}

/// #6499: one who has nowhere to stand clear stays where it is and turns to what was built; one whose walk ends off
/// its point turns there, once.
#[test]
fn i6499_one_with_nowhere_to_stand_back_to_only_turns_to_what_was_built() {
    let (c, town, ground) = standing(&[(1105, 5)]);
    let ways = vec![([at(0, 0), at(0, 0)], 20_000_000)];
    let to = stand_apart(&c, &town, ground, ways, &[(id(1), at(1105, 5))]);
    assert_eq!(to[&id(1)], at(1105, 5));
    let m = Member {
        role: Name::new(replica::activity::ANY).unwrap(),
        body: id(1),
        soul: id(2),
        link: id(3),
        intent: id(4),
    };
    let toward = |p| sim::controller::facing_toward(p, at(0, 0)).unwrap();
    let step = StepClear::back(id(5), &m, (ground, at(1105, 5)), at(0, 0), 0);
    assert_eq!(step.to, (at(1105, 5), toward(at(1105, 5))));
    assert!(step.short_of_it(at(1105, 5)).is_none());
    let step = StepClear::back(id(5), &m, (ground, at(3000, 0)), at(0, 0), 0);
    let rest = step.short_of_it(at(1500, 900)).unwrap();
    assert_eq!(rest.to, (at(1500, 900), toward(at(1500, 900))));
    assert!(rest.short_of_it(at(1500, 900)).is_none());
    let left = StepClear::new(id(5), (id(2), id(4), id(6)), ground, step_to(), 0);
    assert!(left.short_of_it(at(1500, 900)).is_none());
}

fn step_to() -> (Vec3, Quat) {
    (at(3000, 0), Quat::IDENTITY)
}
