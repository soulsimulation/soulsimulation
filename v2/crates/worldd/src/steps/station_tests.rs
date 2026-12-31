use super::*;
use replica::rules::json::parse;

/// #9242: a part 3.6 m by 1.2 m on the ground is kept clear of along its middle, by a hold's reach and half a metre off
/// its long sides, whichever corner its outline starts from.
#[test]
fn i9242_a_lying_part_is_kept_clear_of_off_its_long_sides() {
    let lay = [[-600, 0], [600, 0], [600, -3_600], [-600, -3_600]].map(|p| p.map(|v| v * 1000));
    let turned = [lay[1], lay[2], lay[3], lay[0]];
    for q in [lay, turned] {
        let (mut way, by) = clear_of_lay(&q);
        way.sort_by_key(|p| p.z);
        assert_eq!(way, [-3_600_000, 0].map(|z| Vec3::new(0, 0, z)));
        assert_eq!(by, 600_000 + STEP_CLEAR_WORK);
    }
}

/// #8776: a carrier who waits counts as one who has not come to their place; one whose follow was replaced or goes on,
/// or whose earlier one ended so, does not.
#[test]
fn i8776_a_carrier_who_waits_has_not_come_to_their_place() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    for why in [
        "souls:no-way",
        "souls:follow-lost-place",
        "souls:order-target-gone",
    ] {
        assert!(short_of_its_place(Some((id(3), why)), id(3)), "{why}");
        assert!(!short_of_its_place(Some((id(2), why)), id(3)), "{why}");
    }
    assert!(!short_of_its_place(
        Some((id(3), sim::orders::REPLACED)),
        id(3)
    ));
    assert!(!short_of_its_place(None, id(3)));
}

/// #9202: a crew's walk given up for a body names it in its words and as its fact, one and the same; a member, whom
/// nobody is asked to move, and the ground are in the words alone. When it is tried again is not said here.
#[test]
fn a_walk_given_up_names_one_body_in_its_words_and_its_fact() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let stood = Vec3::new(67_100_000, 0, -26_081_000);
    let there = |member| {
        Some(InTheWay {
            body: id(9),
            stood,
            member,
        })
    };
    let place = "a carrier could not reach its working place";
    for (by, until, said, named) in [
        (
            there(false),
            Until::Ground,
            ": 07:9 is in the way",
            Some((id(9), stood)),
        ),
        (
            there(false),
            Until::At(0),
            ": 07:9 is in the way",
            Some((id(9), stood)),
        ),
        (there(true), Until::At(0), ": a member is in the way", None),
        (None, Until::Ground, ": no ground leads there for it", None),
        (None, Until::At(0), ", though the ground leads there", None),
        (
            None,
            Until::Low(0, true),
            ": something hangs too low there for its head",
            None,
        ),
        (
            None,
            Until::Low(0, false),
            ": it has little room beside something too low for its head",
            None,
        ),
    ] {
        let kept = KeptOff {
            by,
            until,
            rounds: 0,
            back: false,
        };
        if by.is_some() {
            let (hidden, fact) = off_given_up(&kept, |_| false);
            assert_eq!(fact, None);
            assert!(!hidden.detail.contains("07:9"));
            assert!(
                kept.changed(|| false, |_| None),
                "internal movement still observed"
            );
        }
        let (r, fact) = off_given_up(&kept, |_| true);
        assert_eq!(
            (r.name, r.detail, fact),
            ("member.place-unreachable", format!("{place}{said}"), named)
        );
    }
}

#[test]
fn joined_clearance_does_not_take_a_claimed_empty_hand() {
    use replica::bodies::{Body, Class, Family, Resource, SkillShape, Want};
    let name = |n: &str| Name::new(n).unwrap();
    let body = Id::new(Scope([7; 16]), 1).unwrap();
    let tree = Tree::start(body, name("test:body"));
    let rules = Rules::default();
    let hand = name("test:hand");
    let legs = name("test:legs");
    let mut claims = Body::new(Family {
        name: name("test:body"),
        resources: vec![
            Resource {
                name: hand.clone(),
                class: Class::Manipulator,
                slot: Some(1),
            },
            Resource {
                name: legs.clone(),
                class: Class::Locomotion,
                slot: None,
            },
        ],
    });
    let skill = |r| SkillShape {
        name: name("test:skill"),
        claims: vec![Want::Named(r)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    assert!(clearance_hands_free(&tree, &rules, body, &claims));
    claims.start(1, &skill(legs)).unwrap();
    assert!(clearance_hands_free(&tree, &rules, body, &claims));
    claims.start(2, &skill(hand)).unwrap();
    assert!(sim::slots::hands::in_slot(&tree, body, 1).is_none());
    assert!(!clearance_hands_free(&tree, &rules, body, &claims));
    claims.end(2);
    assert!(clearance_hands_free(&tree, &rules, body, &claims));
}

#[test]
fn joined_clearance_does_not_charge_a_replacement_for_failed_places() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let (join, ground, next) = (id(1), id(2), id(3));
    let mut c = JoinedClearance {
        crossing: None,
        child: id(4),
        walk: None,
        boxed: None,
        rejected: BTreeMap::new(),
    };
    for i in 0..sim::spots::RINGS {
        c.rejected.insert(
            (join, ground, Vec3::new(i, 0, 0)),
            ClearanceRejection {
                ground_version: 4,
                body_blocked: false,
                tried_again: false,
            },
        );
    }
    assert!(c.full(join, ground));
    assert!(!c.full(next, ground));
    assert!(!c.full(join, id(5)));
    c.retain(ground, |j| j == next);
    assert!(c.rejected.is_empty());
    assert!(!c.full(next, ground));
}

#[test]
fn joined_clearance_reopens_the_exact_rejected_point_once_under_the_same_join() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let join = id(2);
    let ground = id(1);
    let original = Vec3::new(66_020_000, 0, -26_950_000);
    let key = (join, ground, original);
    let mut clearance = JoinedClearance {
        crossing: None,
        child: id(4),
        walk: None,
        boxed: None,
        rejected: BTreeMap::from([(
            key,
            ClearanceRejection {
                ground_version: 4,
                body_blocked: false,
                tried_again: false,
            },
        )]),
    };
    assert!(clearance.retry_points(join, ground, 4).next().is_none());
    assert!(clearance.retry_points(id(3), ground, 5).next().is_none());
    assert_eq!(
        clearance.retry_points(join, ground, 5).collect::<Vec<_>>(),
        [original]
    );
    clearance.rejected.get_mut(&key).unwrap().body_blocked = true;
    // The proposed recovery chord still has to pass the live body and terrain checks.
    assert_eq!(
        clearance.retry_points(join, ground, 4).collect::<Vec<_>>(),
        [original]
    );
    clearance.rejected.get_mut(&key).unwrap().tried_again = true;
    assert!(clearance.retry_points(join, ground, 6).next().is_none());
}

#[test]
fn blocked_place_names_the_worker_and_that_the_ground_must_change() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let at = Vec3::new(67_000_000, 0, -26_081_000);
    let kept = KeptOff {
        by: None,
        until: Until::Ground,
        rounds: 0,
        back: false,
    };
    let r = off_place(id(6), id(1), at, &kept);
    assert_eq!(r.name, "member.place-unreachable");
    assert_eq!(
        r.detail,
        "07:6 could not reach the working place at (67000, -26081) mm on 07:1: no ground leads there for it. The builders have nothing to do for this: the place is tried again once the ground there has changed or a member joins or leaves. Next, clear the place, or let another worker join."
    );
}

/// #9185: a place a body stands in the way of says who, that the builders have nothing to do, and asks nobody to
/// join again.
#[test]
fn a_place_a_body_stands_in_the_way_of_names_that_body_and_asks_no_builder_for_anything() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let at = Vec3::new(67_000_000, 0, -26_081_000);
    let kept = |by, until| KeptOff {
        by,
        until,
        rounds: 0,
        back: false,
    };
    let back = |by| KeptOff {
        back: true,
        ..kept(by, Until::At(0))
    };
    let there = |member| {
        Some(InTheWay {
            body: id(9),
            stood: at,
            member,
        })
    };
    let place = "07:6 could not reach the working place at (67000, -26081) mm on 07:1";
    let wait = "The builders have nothing to do for this: the place is tried again";
    for (kept, said) in [
        (
            kept(there(false), Until::At(0)),
            format!(
                "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, 07:9 moves away."
            ),
        ),
        (
            kept(there(true), Until::At(0)),
            format!(
                "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, both wait."
            ),
        ),
        (
            back(there(true)),
            format!(
                "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, 07:9 stands back."
            ),
        ),
        (
            kept(there(false), Until::Ground),
            format!(
                "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or the ground there has changed. Next, 07:9 moves away."
            ),
        ),
        (
            kept(None, Until::At(0)),
            format!("{place}, though the ground leads there. {wait} a minute on."),
        ),
        (
            kept(None, Until::Low(0, true)),
            format!(
                "{place}: something hangs too low there for its head. {wait} by another member, or a minute on. Next, one of no more than 1800 mm joins."
            ),
        ),
        (
            kept(None, Until::Low(0, false)),
            format!(
                "{place}: it has little room beside something too low for its head. {wait} by another member, or a minute on."
            ),
        ),
    ] {
        let r = off_place(id(6), id(1), at, &kept);
        assert_eq!((r.name, r.detail), ("member.place-unreachable", said));
    }
}

/// #11082: with the same one in its way who keeps its place, each wait is longer than the last, half an hour at the
/// most, and says so. Another one there, or the same elsewhere, is waited for as at first.
#[test]
fn i11082_a_place_that_one_stays_in_the_way_of_is_tried_ever_less_often() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let at = Vec3::new(67_000_000, 0, -26_081_000);
    let kept = |who, stood| KeptOff {
        by: Some(InTheWay {
            body: id(who),
            stood,
            member: false,
        }),
        until: Until::At(STATION_AGAIN),
        rounds: 0,
        back: false,
    };
    let mut was = kept(9, at);
    for minutes in [2, 4, 8, 16, 30, 30] {
        let mut again = kept(9, at);
        again.again(&was, 0);
        let up = minutes * STATION_AGAIN;
        assert!(!again.due(up - 1) && again.due(up), "{minutes}");
        let said = off_place(id(6), id(1), at, &again).detail;
        let or = format!("once 07:9 has moved, or {minutes} minutes have passed. Next, 07:9");
        assert!(said.contains(&or), "{said}");
        was = again;
    }
    for mut other in [kept(8, at), kept(9, Vec3::ZERO)] {
        other.again(&was, 0);
        assert!(other.due(STATION_AGAIN));
    }
}

#[test]
fn i9380_a_hidden_occupant_can_move_without_being_named() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let who = id(9);
    let at = Vec3::new(67_000_000, 0, -26_081_000);
    let old = InTheWay {
        body: who,
        stood: at,
        member: false,
    };
    let kept = KeptOff {
        by: None,
        until: Until::Near(STATION_AGAIN, Some(old)),
        rounds: 0,
        back: false,
    };
    let said = off_place(id(6), id(1), at, &kept);
    assert!(!said.detail.contains(&show(who)));
    assert!(!said.detail.contains("no ground"));
    assert!(kept.tested().is_none());
    let untouched = || panic!("a near wait must not rescan ground");
    // One direct body lookup at each clock sample. A second
    // enumeration, even for a hidden occupant, would panic here.
    for now in (0..STATION_AGAIN).step_by(50_000) {
        let reads = std::cell::Cell::new(0);
        assert!(!kept.due(now));
        assert!(!kept.changed(untouched, |id| {
            reads.set(reads.get() + 1);
            assert_eq!(id, who);
            Some(at)
        }));
        assert_eq!(reads.get(), 1);
    }
    assert!(kept.changed(untouched, |_| None));
    assert!(kept.changed(untouched, |_| Some(Vec3::ZERO)));
    assert!(!kept.due(STATION_AGAIN - 1));
    assert!(kept.due(STATION_AGAIN));
}

#[test]
fn i9380_a_person_must_keep_every_available_fine_place() {
    use replica::kinds::sizes::Size::{Giant, Standard};
    let points = sim::spots::fine_places(Vec3::ZERO, crate::bodies::ON_PLACE).collect::<Vec<_>>();
    assert_eq!(points.len(), 24);
    let kept = |x, y, size| {
        points
            .iter()
            .all(|&p| sim::spots::kept_by_standing(Standard, p, true, size, Vec3::new(x, y, 0)))
    };
    assert!(kept(499_999, 0, Standard));
    assert!(!kept(500_000, 0, Standard));
    assert!(kept(500_000, 0, Giant));
    assert!(!kept(0, 5_000_000, Giant));
}

/// #9185: a place nothing leads to is tried again once the ground leads there, never by the clock; one a body is in
/// the way of once that body is [`crate::assembly::moved_off`] or gone, and at its time.
#[test]
fn a_kept_off_station_is_tried_again_once_the_ground_or_the_body_has_changed() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let at = Vec3::new(1_000_000, 0, 0);
    let wall = KeptOff {
        by: None,
        until: Until::Ground,
        rounds: 0,
        back: false,
    };
    assert!(!wall.changed(|| false, |_| None) && !wall.due(Micros::MAX));
    assert!(wall.changed(|| true, |_| None));
    let by = Some(InTheWay {
        body: id(9),
        stood: at,
        member: false,
    });
    for until in [Until::Ground, Until::At(60)] {
        let sat = KeptOff {
            by,
            until,
            rounds: 0,
            back: false,
        };
        assert!(!sat.changed(|| false, |_| Some(at)));
        assert!(sat.changed(|| false, |_| Some(Vec3::new(1_200_000, 0, 0))));
        assert!(sat.changed(|| false, |_| None));
    }
    let stands = KeptOff {
        by,
        until: Until::At(60),
        rounds: 0,
        back: false,
    };
    assert!(!stands.changed(|| true, |_| Some(at)));
    assert!(!stands.due(59) && stands.due(60));
    // #8145: what hangs too low there for its head, once it is gone, and at its time; what hangs on its way there, at
    // its time, for the ground leads there all along.
    for there in [true, false] {
        let low = KeptOff {
            by: None,
            until: Until::Low(60, there),
            rounds: 0,
            back: false,
        };
        assert!(!low.changed(|| false, |_| None));
        assert_eq!(low.changed(|| true, |_| None), there);
        assert!(!low.due(59) && low.due(60));
    }
}

/// #8145: who is asked instead of those kept off for their head alone. Two tall ones who joined first, a place too
/// low for either: no one change puts both the others in front, so they are asked together at last.
#[test]
fn i8145_others_stand_in_for_one_or_for_all_who_are_kept_off() {
    let orders = |kept: &[bool]| stand_ins(kept);
    assert!(orders(&[false; 4]).is_empty() && orders(&[true; 4]).is_empty());
    let one = orders(&[true, false, false]);
    assert_eq!(
        one,
        [(Some((0, 1)), vec![1, 0, 2]), (Some((0, 2)), vec![2, 1, 0])]
    );
    let two = orders(&[true, true, false, false]);
    assert_eq!(two.len(), 5);
    let both = |o: &[usize]| o[..2].iter().all(|k| *k > 1);
    assert!(two[..4].iter().all(|(pair, o)| pair.is_some() && !both(o)));
    assert_eq!(two[4], (None, vec![2, 3, 0, 1]));
}

/// Who is sent, of `all` by index, for a crew of two at `t` s, each of `shut` a member and a place too low for them till
/// then: the choice as [`Engine::member_builds`] makes it, with nothing else in the way (#8145).
fn sent(
    all: &[Member],
    tall: &[bool],
    shut: &BTreeMap<(usize, usize), i64>,
    turns: &BTreeMap<Id, Turn>,
    t: i64,
) -> Option<Vec<usize>> {
    let open = |order: &[usize], fresh: bool| {
        (order[..2].iter().enumerate())
            .all(|(p, &m)| shut.get(&(m, p)).is_none_or(|due| !fresh && t >= *due))
    };
    let kept = |m: usize, still: bool| {
        (shut.iter()).any(|(&(who, _), due)| who == m && !(still && t >= *due))
    };
    let who = |still| -> Vec<bool> { (0..all.len()).map(|m| kept(m, still)).collect() };
    let joined: Vec<usize> = (0..all.len()).collect();
    let order = if open(&joined, false) {
        joined
    } else {
        let late = shut.values().any(|due| t >= *due);
        instead((&who(false), &who(true)), late, |(swap, order), fresh| {
            let best = swap.map_or((i64::MAX, 0), |(_, j)| {
                (if j < 2 { 1 } else { -1 }, i64::from(tall[j]))
            });
            open(order, fresh).then(|| (best, order.clone()))
        })?
    };
    let free: Vec<&Member> = order.iter().map(|&k| &all[k]).collect();
    let turn = in_turn(&free, 2, 0, turns, |turn, fresh| {
        let at = |m: &&Member| all.iter().position(|a| a.body == m.body).unwrap();
        let turn: Vec<usize> = turn.iter().map(at).collect();
        open(&turn, fresh).then_some(turn)
    });
    Some(turn.map_or(order, |(_, turn)| turn))
}

/// `n` members, in the order they joined.
fn joined(n: u64) -> Vec<Member> {
    let id = |n| Id::new(Scope([1; 16]), n).unwrap();
    (1..=n)
        .map(|n| Member {
            role: Name::new(replica::activity::ANY).unwrap(),
            body: id(n),
            soul: id(10 + n),
            link: id(20 + n),
            intent: id(30 + n),
        })
        .collect()
}

/// #9142: the second at a side of a standing part is sent to where it has room beside the first and reaches the part.
/// From as far out as a lifter walks it would not.
#[test]
fn i9142_the_second_at_a_side_of_a_standing_part_has_room_and_reaches_it() {
    use sim::activity::carry::{GRIP_REACH, raise};
    let size = replica::kinds::sizes::Size::Standard;
    let spec = Spec {
        height: 6_096_000,
        half_width: 609_500,
        half_thick: 38_000,
        crew: 4,
        symmetric: true,
    };
    let lifts = spec.half_width + raise::Raise::side_for(size);
    for way in [-1, 1] {
        let at = |side: i64, along: i64| Vec3::new(side * lifts, 0, way * along);
        let far = raise::FILE;
        let places = [
            (2, at(1, far)),
            (0, at(-1, 0)),
            (3, at(-1, far)),
            (1, at(1, 0)),
        ];
        let world = sim::ground::scene::Xform::IDENTITY;
        let held = held_from(world, &spec, &places, |_| size).unwrap();
        assert_eq!(held.iter().map(|h| h.0).collect::<Vec<_>>(), [2, 0, 3, 1]);
        let room = size.apart_mm(size) * 1000 + sim::spots::WAY_SLACK;
        for (second, first) in [(0, 3), (2, 1)] {
            let (_, own, on) = held[second];
            assert_eq!((own, on.z), (on, way * room));
            assert_eq!((held[first].1.z, held[first].1.x), (0, on.x));
            let post = Vec3::new(on.x.signum() * spec.half_width, 0, 0);
            assert!(apart(on, post) <= GRIP_REACH, "{}", apart(on, post));
            let out = Vec3::new(on.x.signum() * lifts, 0, on.z);
            assert!(apart(out, post) > GRIP_REACH, "{}", apart(out, post));
        }
    }
}

/// #9142: one of those at a standing part who stopped short of its hold keeps its place among them: who comes next
/// is counted after it, not in its stead, and is the only one sent.
#[test]
fn i9142_one_whose_hands_are_not_on_a_standing_part_yet_is_still_one_of_its_crew() {
    let all = joined(4);
    let hold = |m: &Member| grips::Hold {
        body: m.body,
        grip: String::new(),
        at: Vec3::ZERO,
        hands: [Vec3::ZERO; 2],
    };
    let holds = [hold(&all[1]), hold(&all[0])];
    let got = who_takes(&holds, &all[..3], &[&all[3]]);
    let want = [(1, true), (0, true), (2, false), (3, false)];
    assert_eq!(got, want.map(|(k, on)| (all[k].body, on)));
    // All with their hands on it: only who comes is new.
    let got = who_takes(&holds, &all[..2], &[&all[2], &all[3]]);
    let want = [(1, true), (0, true), (2, false), (3, false)];
    assert_eq!(got, want.map(|(k, on)| (all[k].body, on)));
}

/// #8145: nor do turns send those too tall back for good ([`in_turn`]). Who goes is chosen again whenever somebody's
/// minute is up, so one of them can take the place of a crew that is on its way. A crew that fits begins after 15 s.
#[test]
fn i8145_turns_never_send_those_too_tall_back_for_good() {
    let all = joined(5);
    let begins = |tall: &[bool], low: &[usize], each: i64, turns: &BTreeMap<Id, Turn>| {
        let mut shut = BTreeMap::<(usize, usize), i64>::new();
        let (mut t, mut on_way) = (0, None);
        while t < 900 {
            let due = shut.values().copied().filter(|due| *due > t).min();
            let Some(order) = sent(&all[..tall.len()], tall, &shut, turns, t) else {
                (t, on_way) = (due?, None);
                continue;
            };
            let crew = [order[0], order[1]];
            let since = match on_way {
                Some((was, since)) if was == crew => since,
                _ => t,
            };
            on_way = Some((crew, since));
            let failed: Vec<_> = (low.iter().filter(|p| tall[crew[**p]]))
                .map(|&p| (crew[p], p))
                .collect();
            let end = since + if failed.is_empty() { 15 } else { each };
            if let Some(due) = due.filter(|due| *due < end) {
                t = due;
                continue;
            }
            if failed.is_empty() {
                return Some(end);
            }
            (t, on_way) = (end, None);
            shut.extend(failed.into_iter().map(|f| (f, end + 60)));
        }
        None
    };
    for n in [4, 5] {
        // When each one's last turn ended: every order of them, and with four also two or more at once.
        for code in 0..usize::pow(n, u32::try_from(n).unwrap()) {
            let ended: Vec<usize> = (0..n)
                .map(|k| code / usize::pow(n, u32::try_from(k).unwrap()) % n)
                .collect();
            if n == 5 && ended.iter().collect::<BTreeSet<_>>().len() < n {
                continue;
            }
            let turns = (all.iter().zip(&ended))
                .map(|(m, at)| {
                    let ended = Some(Micros::try_from(*at).unwrap());
                    (
                        m.body,
                        Turn {
                            ended,
                            ..Turn::default()
                        },
                    )
                })
                .collect();
            for who in 0..(1_u32 << n) {
                let who: Vec<bool> = (0..n).map(|k| (who >> k) & 1 == 1).collect();
                for low in [&[0][..], &[1], &[0, 1]] {
                    if who.iter().filter(|t| !**t).count() < low.len() {
                        continue;
                    }
                    for each in [20, 45] {
                        assert!(
                            begins(&who, low, each, &turns).is_some(),
                            "{who:?} {low:?} {each} {ended:?}"
                        );
                    }
                }
            }
        }
    }
}

/// #8145: nobody who could go is left out for good, by the choice stepped through time. A crew of two; each try of one
/// who is too tall for its place takes `each` seconds, and that place is shut to it for a minute after it. When a crew
/// that fits goes, and None if none ever does.
#[test]
fn i8145_those_too_tall_never_relieve_each_other_for_good() {
    let all = joined(5);
    let begins = |tall: &[bool], low: &[usize], each: i64| {
        let (mut t, mut shut) = (0, BTreeMap::<(usize, usize), i64>::new());
        while t < 3_000 {
            let order = sent(&all[..tall.len()], tall, &shut, &BTreeMap::new(), t);
            let Some(order) = order else {
                t += 1;
                continue;
            };
            let fails = |p: &&usize| tall[order[**p]];
            let failed: Vec<(usize, usize)> =
                low.iter().filter(fails).map(|&p| (order[p], p)).collect();
            if failed.is_empty() {
                return Some(t);
            }
            t += each;
            shut.extend(failed.into_iter().map(|f| (f, t + 60)));
        }
        None
    };
    let (tall, usual) = (true, false);
    for each in [10, 21, 30, 45, 61] {
        // Three tall ones and two usual ones: the first fails once, then the other usual one goes in its stead.
        let five = [tall, usual, tall, tall, usual];
        assert_eq!(begins(&five, &[0], each), Some(each));
        assert_eq!(
            begins(&[tall, tall, usual, usual], &[0, 1], each),
            Some(each)
        );
    }
    for n in 2..=5 {
        for who in 0..(1_u32 << n) {
            let who: Vec<bool> = (0..n).map(|k| (who >> k) & 1 == 1).collect();
            for low in [&[0][..], &[1], &[0, 1]] {
                let enough = who.iter().filter(|t| !**t).count() >= low.len();
                for each in (5..100).step_by(5) {
                    assert_eq!(
                        begins(&who, low, each).is_some(),
                        enough,
                        "{who:?} {low:?} {each}"
                    );
                }
            }
        }
    }
}

/// #9185: work that needs a kept-off place gives way to the next part, then to the next place; with nothing else to
/// do its reason is the build's, and once its time is up it is tried again. A place whose time is up never comes
/// before other work.
#[test]
fn a_kept_off_station_gives_way_to_other_work_and_is_tried_again_when_its_time_is_up() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let ground = id(1);
    let v = |x: i64| Vec3::new(x, 0, 0);
    let off = |x: i64, again: Micros| StationOff {
        body: id(3),
        node: ground,
        at: v(x),
        kept: KeptOff {
            by: None,
            until: Until::At(again),
            rounds: 0,
            back: false,
        },
        joins: BTreeSet::new(),
        said: refusal("member.place-unreachable", x.to_string()),
    };
    // Parts 11 and 12, for places 1 and 2, in that order; a part's station is at its own number.
    let choose = |avoid: &BTreeSet<(u64, Id)>| {
        [(1, 11), (1, 12), (2, 11), (2, 12)]
            .into_iter()
            .find(|&(slot, part)| !avoid.contains(&(slot, id(part))))
            .map(|(slot, part)| {
                let at = i64::try_from(part).unwrap();
                (
                    Some((id(part), slot)),
                    vec![(ground, v(at), Quat::IDENTITY)],
                )
            })
            .ok_or_else(|| refusal("member.part-missing", ""))
    };
    let job = |off: &[StationOff], now| {
        around_stations(
            off,
            &[id(3)],
            now,
            choose,
            |_| None,
            |s, _| assert!(!s.low()),
        )
        .map(|w| w.0)
    };
    assert_eq!(job(&[], 0).unwrap(), Some((id(11), 1)));
    assert_eq!(job(&[off(11, 60)], 0).unwrap(), Some((id(12), 1)));
    assert_eq!(job(&[off(11, 60)], 60).unwrap(), Some((id(12), 1)));
    let both = [off(11, 60), off(12, 90)];
    let said = job(&both, 59).unwrap_err().refusal;
    assert_eq!(
        (said.name, said.detail.as_str()),
        ("member.place-unreachable", "11")
    );
    assert_eq!(job(&both, 60).unwrap(), Some((id(11), 1)));
    // #8145: too low for the head of the one who was sent there, the place is still another's to go to.
    let low = StationOff {
        kept: KeptOff {
            by: None,
            until: Until::Low(60, true),
            rounds: 0,
            back: false,
        },
        ..off(11, 0)
    };
    for (who, part) in [(3, 12), (4, 11)] {
        let low = std::slice::from_ref(&low);
        let passed = std::cell::Cell::new(0);
        let count = |s: &StationOff, _| passed.set(passed.get() + usize::from(s.low()));
        let work = around_stations(low, &[id(who)], 0, choose, |_| None, count);
        assert_eq!(work.unwrap().0, Some((id(part), 1)), "{who}");
        assert_eq!(passed.get(), usize::from(who == 3), "{who}");
    }
    // #9142: in a take-apart another goes in its stead where its head or others of its build kept it off, and nobody
    // where the ground or a stranger does.
    let by = |member| {
        Some(InTheWay {
            body: id(9),
            stood: v(0),
            member,
        })
    };
    for (by, until, goes) in [
        (None, Until::At(60), true),
        (by(true), Until::At(60), true),
        (None, Until::Low(60, false), true),
        (by(false), Until::At(60), false),
        (None, Until::Ground, false),
        (None, Until::Near(60, None), false),
    ] {
        let kept = StationOff {
            kept: KeptOff {
                by,
                until,
                rounds: 0,
                back: false,
            },
            ..off(11, 0)
        };
        assert_eq!(kept.lets_another(id(3), ground, v(11)), goes);
        assert!(!kept.lets_another(id(4), ground, v(11)));
        assert!(!kept.lets_another(id(3), ground, v(12)));
    }
    // #9363: do not reclaim a crossing station even when its ordinary
    // timer has expired. Another piece or another place can be used now.
    let across = |w: &Work| {
        (w.0 == Some((id(11), 1))).then(|| {
            crate::assembly::way_blocked(Some(sim::activity::Tested::Body(id(8))), "crossing")
        })
    };
    assert_eq!(
        around_stations(&[], &[], 0, |_| choose(&BTreeSet::new()), across, |_, _| ())
            .unwrap_err()
            .tested,
        Some(sim::activity::Tested::Body(id(8)))
    );
    assert_eq!(
        around_stations(&[], &[], 0, choose, across, |_, _| ())
            .unwrap()
            .0,
        Some((id(12), 1))
    );
    assert_eq!(
        around_stations(&both, &[], 60, choose, across, |_, _| ())
            .unwrap()
            .0,
        Some((id(11), 2))
    );
    assert_eq!(job(&[], 0).unwrap(), Some((id(11), 1)));
}

/// #7794: a part's own outline is its two level sides, however it is turned: standing it is only as deep as it is;
/// one that leans has none.
#[test]
fn i7794_a_parts_own_outline_is_its_level_sides() {
    for file in [
        "construction/rack_upright_12ft.json",
        "carpentry/timber_bent.json",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds")
            .join(file);
        let load = Load::of(&parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap();
        let half = load.half;
        assert!(half.z < half.x && half.x < half.y, "{file}: {half:?}");
        let spans = |rot: Quat| {
            let x = sim::ground::scene::Xform {
                pos: Vec3::ZERO,
                rot,
            };
            let q = own_outline(&load, &x)?;
            let span = |i: usize| {
                let of = q.map(|p| p[i]);
                (of.iter().max().unwrap() - of.iter().min().unwrap()) / 2_000
            };
            Some([span(0), span(1)])
        };
        let (wide, thin) = (half.x / 1_000, half.z / 1_000);
        assert_eq!(spans(Quat::IDENTITY), Some([wide, thin]), "{file} stands");
        let turned = spans(Quat::from_yaw_mdeg(90_000).unwrap()).unwrap();
        assert!(
            (turned[0] - thin).abs() <= 1 && (turned[1] - wide).abs() <= 1,
            "{file} turned: {turned:?}"
        );
        // 15 degrees off upright.
        let leans = Quat::new(1_064_555_814, 140_151_432, 0, 0).unwrap();
        assert_eq!(spans(leans), None, "{file} leans");
    }
}

/// #9070 (R88): for each shipped part with `crew.carry_mm`, laid as it is carried, the world's build stands its
/// back and front carriers as far along it as a Soul's client does. The client's formula (soul
/// `src/carry/carry.mjs`, `loadOf` and `gripSpot`), restated: along = `p[axis] - middle` for the entry's back and
/// front places `p` (mm, its own frame; `axis` its long axis, `middle` half its height when that is y, else 0),
/// from the load's middle on the plan along its + end. Across, the two differ by design: the world stands them
/// `put_off_mm` off the line on opposite sides (the front on its left), the client on the line while unseated.
#[test]
fn i9070_each_parts_carriers_stand_as_far_along_it_as_the_client_says() {
    for (file, off) in [
        ("construction/deck_beam.json", 450_000),
        ("construction/rack_beam.json", 450_000),
        ("carpentry/timber_rail.json", 450_000),
        ("construction/plywood_sheet.json", 0),
        ("construction/two_by_four.json", 0),
        ("construction/stair_flight.json", 0),
        ("construction/rack_upright_12ft.json", 0),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds")
            .join(file);
        let bytes = std::fs::read_to_string(path).unwrap();
        let entry = parse(&bytes).unwrap();
        let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
        let text = replica::kinds::entry::entry_to_kind(&bytes).unwrap();
        let mut kinds = replica::kinds::Kinds::default();
        let full = kinds.load(&[(&k, &text)])[0].clone();
        let carry = replica::kinds::crew::Crew::read(&entry)
            .unwrap()
            .and_then(|c| c.carry_mm)
            .unwrap();
        let bounds: Vec<i64> = entry
            .get("geometry")
            .and_then(|g| g.get("bounds_mm"))
            .and_then(Json::arr)
            .unwrap()
            .iter()
            .map(|v| match v {
                Json::Int(n) => i64::try_from(*n).unwrap(),
                _ => panic!("a bound"),
            })
            .collect();
        let entries = Json::Obj(vec![(k.clone(), entry)]);
        let stated = Stated::read(&entries);
        let load = &stated.loads[&k];
        // Laid as it is carried, at the origin.
        let pose = load.turn;
        let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
        let got = stations(
            load,
            &stated.grips[&k],
            (Vec3::ZERO, pose),
            &entries,
            &full,
            &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
            |_, _, _| None,
        )
        .unwrap();
        // The client's: its long axis and middle, and its line on the plan, its + end ahead.
        let axis = [load.long.x, load.long.y, load.long.z]
            .iter()
            .position(|&c| c != 0)
            .unwrap();
        let middle = if axis == 1 { bounds[1] / 2 } else { 0 };
        let along = carry.map(|p| (p[axis] - middle) * 1_000);
        let mid = pose.rotate(load.middle).unwrap();
        let line = pose.rotate(load.long).unwrap();
        let l = (line.x as f64).hypot(line.z as f64);
        let (ux, uz) = (line.x as f64 / l, line.z as f64 / l);
        // The front first, then the back.
        for (p, (a, across)) in got.iter().zip([(along[1], -off), (along[0], off)]) {
            let (dx, dz) = ((p.x - mid.x) as f64, (p.z - mid.z) as f64);
            let (said_along, said_across) = (dx * ux + dz * uz, uz * dx - ux * dz);
            assert!(
                (said_along - a as f64).abs() <= 1.0,
                "{file}: along {said_along} vs the client's {a}"
            );
            assert!(
                (said_across - across as f64).abs() <= 1.0,
                "{file}: across {said_across} vs {across}"
            );
        }
    }
}

#[test]
fn lying_end_stations_use_the_part_fields_from_the_served_catalogue() {
    let bytes = include_str!("../../../../../content/kinds/construction/deck_beam.json");
    let entry = parse(bytes).unwrap();
    let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
    let text = replica::kinds::entry::entry_to_kind(bytes).unwrap();
    let mut kinds = replica::kinds::Kinds::default();
    let names = kinds.load(&[(&k, &text)]);
    let full = &names[0];
    let entries = Json::Obj(vec![(k.clone(), entry)]);
    let stated = Stated::read(&entries);
    let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
    let positions = |origin| {
        stations(
            &stated.loads[&k],
            &stated.grips[&k],
            (origin, Quat::IDENTITY),
            &entries,
            full,
            &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
            |_, _, _| None,
        )
    };
    // #9070: as far along it as its entry's `crew.carry_mm` says, `crew.put_off_mm` off its line, the front on
    // its left (-x, its length along +z).
    let crew = replica::kinds::crew::Crew::read(&entries.get(&k).unwrap().clone())
        .unwrap()
        .unwrap();
    let [back, front] = crew.carry_mm.unwrap();
    let off = crew.put_off_mm.unwrap() * 1_000;
    let points = positions(Vec3::ZERO).unwrap();
    assert_eq!(
        points,
        [
            Vec3::new(-off, 0, front[2] * 1_000),
            Vec3::new(off, 0, back[2] * 1_000)
        ]
    );
    assert_eq!(
        points,
        [
            Vec3::new(-450_000, 0, 760_000),
            Vec3::new(450_000, 0, -760_000)
        ]
    );
    assert_eq!(
        positions(Vec3::new(0, 0, i64::MAX)).unwrap_err().name,
        "member.stance-invalid"
    );
}

/// #9070: the build stands a crew where the part's entry says (`crew`), the source a Soul's client reads too: a
/// standing frame's holders at `hold_mm`, refused when that is beyond a grip's reach of their hands; a
/// lying part's carriers at `carry_mm`, `put_off_mm` off its line; with no section, its own places on its line; a
/// section that does not read refused `member.stance-invalid`.
#[test]
fn i9070_stations_stand_a_crew_where_the_entry_says() {
    let at = |file: &str, edit: &dyn Fn(&mut Json)| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds")
            .join(file);
        let bytes = std::fs::read_to_string(path).unwrap();
        let mut entry = parse(&bytes).unwrap();
        edit(&mut entry);
        let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
        let text = replica::kinds::entry::entry_to_kind(&bytes).unwrap();
        let mut kinds = replica::kinds::Kinds::default();
        let full = kinds.load(&[(&k, &text)])[0].clone();
        let entries = Json::Obj(vec![(k.clone(), entry)]);
        let stated = Stated::read(&entries);
        let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
        // A frame stands as its entry has it (unturned: its plane its x and y); a lying part lies along +z.
        stations(
            &stated.loads[&k],
            &stated.grips[&k],
            (Vec3::ZERO, Quat::IDENTITY),
            &entries,
            &full,
            &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
            |_, _, _| None,
        )
    };
    let crew = |e: &mut Json, v: &str| {
        if let Json::Obj(o) = e {
            o.retain(|(k, _)| k != "crew");
            o.push(("crew".into(), parse(v).unwrap()));
        }
    };
    let frame = "construction/rack_upright.json";
    let mut sides: Vec<_> = at(frame, &|_| {})
        .unwrap()
        .into_iter()
        .map(|p| (p.x, p.z))
        .collect();
    sides.sort();
    assert_eq!(
        sides,
        [(-960_000, 0), (960_000, 0)],
        "the frame's holders at hold_mm"
    );
    let held = at(frame, &|e| {
        crew(e, r#"{"hold_mm": [[-1200, 0, 300], [1200, 0, 300]]}"#)
    })
    .unwrap();
    assert!(
        held.iter()
            .all(|p| p.x.abs() == 1_200_000 && p.z == 300_000),
        "{held:?}"
    );
    // The rack-bay playtest's old holders' places, 1.6 m out and 0.5 m off the frame: 1.1 m from the hands at its edge.
    let beyond = at(frame, &|e| {
        crew(e, r#"{"hold_mm": [[-1600, 0, 500], [1600, 0, 500]]}"#)
    });
    assert_eq!(beyond.unwrap_err().name, "part.grip-out-of-reach");
    let rail = "carpentry/timber_rail.json";
    assert_eq!(
        at(rail, &|_| {}).unwrap(),
        [
            Vec3::new(-450_000, 0, 963_000),
            Vec3::new(450_000, 0, -963_000)
        ],
        "the rail's carriers at carry_mm, put_off_mm off its line"
    );
    let own = at(rail, &|e| {
        if let Json::Obj(o) = e {
            o.retain(|(k, _)| k != "crew");
        }
    })
    .unwrap();
    let entry = parse(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../content/kinds")
                .join(rail),
        )
        .unwrap(),
    )
    .unwrap();
    let [back, front] = Load::of(&entry).unwrap().places();
    assert_eq!(
        own,
        [Vec3::new(0, 0, front), Vec3::new(0, 0, back)],
        "no crew: its own places"
    );
    let bad = at(rail, &|e| crew(e, r#"{"put_off_mm": 0}"#));
    assert_eq!(bad.unwrap_err().name, "member.stance-invalid");
}

#[test]
fn extreme_stations_do_not_reach_clearance_geometry() {
    use replica::kinds::sizes::Size::Medium;
    let far = i64::MAX / 1000 * 1000;
    for (ends, off) in [([-far, far], 450_000), ([-850_000, 850_000], far)] {
        assert_eq!(
            working_side(
                ([-1_197_000, 1_197_000], ends, [Medium; 2]),
                (off, [vec![[ends[1], off]], vec![[ends[0], off]]]),
                None,
                |_, _| panic!("unbounded clearance probe")
            ),
            None
        );
    }
    let mut load = Load::board();
    assert!(end_contacts(&load).is_some());
    load.grips = [-far, far];
    assert_eq!(end_contacts(&load), None);
    load.half_length = i64::MAX;
    assert_eq!(end_contacts(&load), None);
}

/// #8145: a wider body stands as far off a long part as it needs to be clear of it, and near enough to its hold to
/// have as much to spare in its reach; the usual body stands where the entry says.
#[test]
fn a_wider_body_stands_as_far_off_a_part_as_its_own_body_needs() {
    use replica::kinds::sizes::Size::{Large, Medium, Small, Standard};
    let load = Load {
        half_width: 51_000,
        ..Load::board()
    };
    let (reach, hold) = (sim::activity::carry::GRIP_REACH, 1_197_000);
    let clear = |size: replica::kinds::sizes::Size| {
        (size.radius_mm() + sim::ground::CUT_ROOM) * 1000 + load.half_width
    };
    let at = |size, along| stand_offs(&load, size, [along, 450_000], hold);
    for along in [hold, 850_000, 760_000] {
        assert_eq!(at(Standard, along), [[along, 450_000]]);
        assert_eq!(at(Small, along), [[along, 450_000]]);
        // Five centimetres each way, and the end of its reach further than that.
        let [there, off] = at(Medium, along)[0];
        assert_eq!(off, clear(Medium) + 50_000);
        assert!((off + 50_000).pow(2) + (hold - there).pow(2) <= reach.pow(2));
    }
    // Beside its hold it stays; where the entry has it too little to spare, it goes nearer; from the back too.
    assert_eq!(at(Medium, hold)[0][0], hold);
    assert_eq!(at(Medium, 760_000)[0][0], 860_000);
    let back = stand_offs(&load, Medium, [-760_000, 450_000], -hold);
    assert_eq!(back[0], [-860_000, clear(Medium) + 50_000]);
    // Whichever place it is, its hold is in reach from there and the part is clear of it.
    for size in [Medium, Large] {
        let places = at(size, 760_000);
        assert!(!places.is_empty());
        for [along, off] in places {
            assert!(off >= clear(size) && off.pow(2) + (hold - along).pow(2) <= reach.pow(2));
        }
    }
    assert!(at(Medium, hold - reach).is_empty());
    assert!(stand_offs(&load, Medium, [hold, 800_000], hold).is_empty());
    let wide = Load {
        half_width: i64::MAX,
        ..load
    };
    assert!(stand_offs(&wide, Medium, [hold, 450_000], hold).is_empty());
}

#[test]
fn side_by_side_places_need_room_for_both_workers() {
    use replica::kinds::sizes::Size::{self, Large, Medium, Standard};
    let grips = [-1_197_000, 1_197_000];
    let ends = [-850_000, 850_000];
    let load = Load {
        half_width: 25_500,
        ..Load::board()
    };
    let said = 450_000;
    let own = |size, i: usize| stand_offs(&load, size, [ends[1 - i], said], grips[1 - i]);
    let choose = |classes: [Size; 2], preferred, clear: fn(usize, [i64; 2]) -> bool| {
        let own = [own(classes[0], 0), own(classes[1], 1)];
        working_side((grips, ends, classes), (said, own), preferred, clear)
    };
    let entry = |front: i64, back: i64| Some([[850_000, front], [-850_000, back]]);
    // A wide pair fits together inside the end posts but not beside
    // the holders on the opposite side. Keep both end grips in reach.
    let inner = |_: usize, p: [i64; 2]| p[1] <= -478_000;
    let [along, wide] = own(Medium, 0)[0];
    assert_eq!(along, 850_000);
    assert_eq!(choose([Medium; 2], None, inner), entry(-wide, -wide));
    assert_eq!(choose([Medium; 2], Some(said), inner), entry(-wide, -wide));
    let outer = |_: usize, p: [i64; 2]| p[1] >= 478_000;
    assert_eq!(choose([Medium; 2], None, outer), entry(wide, wide));
    // #8145: where the entry says when nobody is in the way there, else each as far off as it needs itself, on
    // opposite sides when both are free.
    let all = |_: usize, _: [i64; 2]| true;
    assert_eq!(choose([Medium; 2], None, all), entry(said, -said));
    assert_eq!(choose([Medium; 2], Some(said), all), entry(said, said));
    let beside = |_: usize, p: [i64; 2]| p[1].abs() >= 478_000;
    assert_eq!(choose([Medium; 2], None, beside), entry(wide, -wide));
    assert_eq!(choose([Medium; 2], Some(said), beside), entry(wide, wide));
    // The next of its own places where the first is not clear.
    let past = |_: usize, p: [i64; 2]| p[1].abs() >= 478_000 && p[0].abs() > 850_000;
    let next = own(Medium, 0)[1];
    assert_eq!(
        choose([Medium; 2], None, past),
        Some([next, next.map(|v| -v)])
    );
    assert_eq!(choose([Medium; 2], None, |_, _| false), None);
    // A space clear at just one end is not a working side.
    assert_eq!(choose([Medium; 2], None, |i, _| i == 0), None);
    let none = |_: usize, _: [i64; 2]| false;
    assert_eq!(choose([Medium; 2], Some(-said), none), entry(-said, -said));
    assert_eq!(choose([Standard; 2], None, inner), None);
    assert_eq!(choose([Standard; 2], Some(said), inner), entry(said, said));
    // Each stands as far off as it needs itself.
    let each = |i: usize, p: [i64; 2]| p[1] > [478_000, 588_000][i];
    let two = [own(Medium, 0)[0], own(Large, 1)[0]];
    assert_eq!(choose([Medium, Large], None, each), Some(two));
    let near = ([-550_000, 550_000], [-350_000, 350_000], [Medium; 2]);
    let here = [vec![[350_000, said]], vec![[-350_000, said]]];
    assert_eq!(working_side(near, (said, here), None, inner), None);
    // Holds inside the ends: nearer to them is nearer to each other, and the two keep their room.
    let (grips, ends) = ([-300_000, 300_000], [-600_000, 600_000]);
    let own = |i: usize| stand_offs(&load, Large, [ends[1 - i], said], grips[1 - i]);
    let choose = |clear: fn(usize, [i64; 2]) -> bool| {
        let pair = (grips, ends, [Large; 2]);
        working_side(pair, (said, [own(0), own(1)]), None, clear).expect("a place each")
    };
    let first = own(0)[0];
    assert_eq!(first[0], 400_000);
    assert_eq!(choose(beside), [first, first.map(|v| -v)]);
    let [front, back] = choose(outer);
    assert!(own(0).contains(&front) && own(1).contains(&back));
    assert!(
        front[0] - back[0] >= Large.room_mm(Large) * 1000,
        "{front:?} {back:?}"
    );
}

// Three sides of a low planter. Reversing its last board reverses the
// sign of the working offset, but the outside stays on the same side.
#[test]
fn working_side_follows_the_solid_faces_of_an_assembly() {
    use sim::ground::scene::Solid;
    let wall = |x0, x1, z0, z1| Solid {
        ring: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
        y0: 0,
        y1: 600_000,
        loose: false,
        lying: false,
    };
    let mut pieces = vec![
        wall(-1_600_000, -1_500_000, 0, 1_100_000),
        wall(1_500_000, 1_600_000, 0, 1_100_000),
    ];
    let side = |axis, pieces: &[Solid]| {
        open_side(
            Vec3::ZERO,
            [axis, 0],
            1_500_000,
            500_000,
            [-800_000, 800_000].map(|along| (along, sim::ground::BODY_HIGH)),
            pieces,
        )
    };
    assert_eq!(side(1_500_000, &pieces), None);
    pieces.push(wall(-1_500_000, 1_500_000, 1_100_000, 1_200_000));
    assert_eq!(side(1_500_000, &pieces), Some(-500_000));
    assert_eq!(side(-1_500_000, &pieces), Some(500_000));
    pieces.push(wall(770_000, 830_000, -550_000, -450_000));
    assert_eq!(side(1_500_000, &pieces), None);
    pieces[3].y0 = sim::ground::BODY_HIGH * 1000;
    pieces[3].y1 = pieces[3].y0 + 100_000;
    assert_eq!(side(1_500_000, &pieces), Some(-500_000));
    pieces[0].y1 = sim::ground::BODY_LOW * 1000;
    assert_eq!(side(1_500_000, &pieces), None);
}

// #8145: two walls and a tie from one to the other, 1.80 m up. A usual body walks out under the tie, so either side
// of a part between the walls will do. One whose head is over it would be shut in: both stand outside.
#[test]
fn working_side_of_a_taller_body_is_the_one_it_can_leave() {
    use sim::ground::scene::Solid;
    let wall = |x0, x1, z0, z1, y0, y1| Solid {
        ring: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
        y0,
        y1,
        loose: false,
        lying: false,
    };
    let pieces = [
        wall(-1_600_000, -1_500_000, 0, 1_100_000, 0, 2_500_000),
        wall(1_500_000, 1_600_000, 0, 1_100_000, 0, 2_500_000),
        wall(
            -1_500_000, 1_500_000, 1_100_000, 1_200_000, 1_800_000, 1_900_000,
        ),
    ];
    let side = |highs: [i64; 2]| {
        let heads = [(-800_000, highs[0]), (800_000, highs[1])];
        open_side(
            Vec3::ZERO,
            [1_500_000, 0],
            1_500_000,
            500_000,
            heads,
            &pieces,
        )
    };
    let usual = sim::ground::BODY_HIGH;
    assert_eq!(side([usual; 2]), None);
    // Either of them tall: both stand on one side of it.
    for highs in [[2_000, 2_000], [2_000, usual], [usual, 2_000]] {
        assert_eq!(side(highs), Some(-500_000), "{highs:?}");
    }
}

#[test]
fn absent_defaults_and_invalid_stations_are_distinct() {
    // #9070: where a crew stands is the entry's `crew` ([`crew_of`]); the raise's foot is the one such field left.
    for key in ["member_raise_foot_mm"] {
        assert_eq!(station_distance(None, key), Ok(None));
        let distance = |field: &str| {
            let entry = Json::object([("state", Json::object([(key, parse(field).unwrap())]))]);
            station_distance(Some(&entry), key)
        };
        for bad in [
            r#"{"type":"int","unit":"mm"}"#,
            r#"{"type":"int","unit":"cm","default":5}"#,
            r#"{"type":"bool","unit":"mm","default":5}"#,
            r#"{"type":"int","unit":"mm","default":"5"}"#,
            r#"{"type":"int","unit":"mm","default":9223372036854776}"#,
        ] {
            let r = distance(bad).unwrap_err();
            assert_eq!(r.name, "member.stance-invalid");
            assert!(r.detail.contains(key));
        }
        let negative = distance(r#"{"type":"int","unit":"mm","default":-5}"#);
        assert_eq!(negative, Ok(Some(-5000)));
    }
    assert!(check_delta(Vec3::new(i64::MIN, 0, i64::MIN), Vec3::ZERO).is_err());
    assert!(check_delta(Vec3::ZERO, Vec3::new(i64::MIN, 0, 0)).is_err());
}

#[test]
fn station_grid_rejects_wrapping_cells_and_extreme_search_rings() {
    for mm in [34_359_738_368_000_i64, 9_223_372_036_854_775] {
        for sign in [1, -1] {
            let n = sign * 1000 * mm;
            for target in [Vec3::new(n, 0, 0), Vec3::new(0, 0, n)] {
                assert_eq!(
                    check_delta(Vec3::new(sign * 1_000_000, 0, sign * 1_000_000), target)
                        .unwrap_err()
                        .name,
                    "member.stance-invalid"
                );
            }
        }
    }
}
