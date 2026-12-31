use super::*;

/// #8717: a way that is not clear is refused in one place ([`way_blocked`]), which states what the refusal was
/// tested against. The name is written as a literal only at [`WAY_BLOCKED`] and in the carry's own geometry, whose
/// caller states the fact. A new literal anywhere else in the engine's source fails here.
#[test]
fn a_blocked_way_is_named_in_one_place() {
    // File (from `v2/crates`), how many literals, and what its conversion waits for.
    let listed = [
        ("worldd/src/assembly.rs", 1, "the constant itself"),
        (
            "sim/src/activity/carry/ways.rs",
            1,
            "the load's sweep: its caller states what was met (`met_at_rest`)",
        ),
    ];
    let literal = format!("\"{WAY_BLOCKED}\"");
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = BTreeMap::new();
    let mut dirs = vec![crates.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("a source folder") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                // A crate's `tests` folder asserts the name as the wire has it; build output is not source.
                if !matches!(name, "tests" | "target" | "benches") {
                    dirs.push(path);
                }
                continue;
            }
            if !name.ends_with(".rs") || name == "tests.rs" || name.ends_with("_tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file");
            let n = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .map(|l| l.matches(&literal).count())
                .sum::<usize>();
            if n > 0 {
                let rel = path.strip_prefix(&crates).expect("under crates");
                found.insert(rel.to_string_lossy().replace('\\', "/"), n);
            }
        }
    }
    let want: BTreeMap<String, usize> = listed
        .iter()
        .map(|(file, n, _)| ((*file).to_owned(), *n))
        .collect();
    assert_eq!(
        found, want,
        "`{WAY_BLOCKED}` is made by `way_blocked` alone; else only here: {listed:?}"
    );
}

/// #8717: a body in a closed thing is read with the outermost thing that closes it, by the thing's plain kind: in
/// one closed thing that one, in a closed thing inside another the outer one. With no closed kinds, or kinds named
/// in full, it is read as in the open.
#[test]
fn a_body_in_a_closed_thing_is_read_with_the_outermost_thing_that_closes_it() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    for rests in [Rests::Floor, Rests::Within] {
        let w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], rests);
        let [inner, outer] = w.holders;
        let around = Around {
            level: &|_| true,
            body: &|b| (b == w.stranger).then_some((false, replica::kinds::sizes::Build::STANDARD)),
            clear: &|_, _, _, _| true,
            points: &|_, _, _| None,
        };
        let is_body = |k: &str| replica::world_model::plain(k) == "test:walker";
        let within = |closed: &dyn Fn(&str) -> bool| {
            others(
                &w.tree, w.ground, &w.bodies, w.now, &is_body, closed, &around,
            )
            .expect("every body is placed")
            .iter()
            .find(|o| o.id == w.stranger)
            .expect("the body not of the crew")
            .within
        };
        let full = kind_of(&w.tree, inner).expect("its kind");
        let outermost = match rests {
            Rests::Within => outer,
            _ => inner,
        };
        assert_eq!(
            within(&|k| k == "test:holder"),
            Some(outermost),
            "{rests:?}"
        );
        assert_eq!(within(&|_| false), None, "{rests:?}: no closed kinds");
        assert_eq!(
            within(&|k| k == full.as_str()),
            None,
            "{rests:?}: full names"
        );
        // The set the world keeps, made from the kinds' entries, is read the same way.
        let kinds: std::collections::BTreeSet<String> = ["test:holder".to_owned()].into();
        assert_eq!(within(&|k| kinds.contains(k)), Some(outermost), "{rests:?}");
    }
}

/// #8717 part 1b, a place passed over is tried again when the thing its reason names is elsewhere or when a member
/// has joined since, and on no other pass: not while nothing has changed, and not when a member has left. One whose
/// reason names no thing waits for a member or a minute.
#[test]
fn a_place_passed_over_is_tried_again_when_its_thing_moves_or_a_member_joins() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    let (mut w, moved) = (world(8_000_000), world(8_100_000));
    let thing = w.holders[0];
    assert_eq!(thing, moved.holders[0], "the same thing, elsewhere");
    assert_ne!(rested(&w.tree, thing), rested(&moved.tree, thing));
    let (plan, slot) = (w.ground, 7);
    let [a, b] = w.bodies;
    let reason = |thing| Stated {
        refusal: refusal("part.out-of-reach", "no way in".to_owned()),
        tested: Some(Tested::AtRest {
            thing,
            loose: false,
        }),
    };
    let minute = TRIED_AGAIN_AFTER;
    let pass = |w: &mut PutWorld, thing| {
        let said = w
            .asm
            .skip(&w.tree, (plan, slot), reason(thing), [a].into(), None, 0);
        assert_eq!(w.asm.skipped(plan, slot).map(|s| &s.refusal), Some(&said));
        assert_eq!(w.asm.skipped_fact(plan, &said), reason(thing).tested);
    };
    for named in [Some(thing), None] {
        pass(&mut w, named);
        for joins in [[a].into(), std::collections::BTreeSet::new()] {
            w.asm
                .retry_skipped(&w.tree, plan, &joins, &|_| None, minute - 1);
            assert!(w.asm.skipped(plan, slot).is_some(), "nothing has changed");
        }
        w.asm
            .retry_skipped(&moved.tree, plan, &[a].into(), &|_| None, 0);
        assert_eq!(
            w.asm.skipped(plan, slot).is_some(),
            named.is_none(),
            "the thing has moved"
        );
        pass(&mut w, named);
        w.asm
            .retry_skipped(&w.tree, plan, &[a, b].into(), &|_| None, 0);
        assert!(w.asm.skipped(plan, slot).is_none(), "a member has joined");
        // A minute on, with nothing changed: only where the reason names nothing to wait for.
        pass(&mut w, named);
        w.asm
            .retry_skipped(&w.tree, plan, &[a].into(), &|_| None, minute);
        assert_eq!(w.asm.skipped(plan, slot).is_none(), named.is_none());
    }
}

/// #6503: where several things lie in the way, the place is tried again once any one of them is moved, not only the
/// first or one that is named. What counts is where each lay when it was read: one moved between then and the moment
/// the place is passed over has it tried again at once.
#[test]
fn i6503_a_place_passed_over_for_several_things_is_tried_again_when_any_one_is_moved() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    let (mut w, here, moved) = (world(8_000_000), world(8_000_000), world(8_100_000));
    let (stays, moves) = (w.ground, w.holders[0]);
    assert_eq!(rested(&w.tree, stays), rested(&moved.tree, stays));
    let (plan, slot) = (w.ground, 7);
    let joins: std::collections::BTreeSet<Id> = [w.bodies[0]].into();
    let later = 2 * TRIED_AGAIN_AFTER;
    let pass = |w: &mut PutWorld, passed: &Tree, (named, watch): (&[Id], &[Id]), part| {
        let reason = Stated {
            refusal: refusal("carry.unbalanced", "it would tip".to_owned()),
            tested: named.first().map(|t| Tested::AtRest {
                thing: Some(*t),
                loose: true,
            }),
        };
        let read = watch.iter().map(|t| (*t, rested(&w.tree, *t))).collect();
        (w.asm).skip_lying(
            passed,
            (plan, slot),
            reason,
            joins.clone(),
            (named, read, part),
            0,
        )
    };
    // What is named, what is watched, and whether the other's move has the place tried again.
    for (named, watch, tried) in [
        (vec![stays, moves], vec![stays, moves], true),
        (vec![stays], vec![stays, moves], true),
        (vec![stays], vec![stays], false),
        (vec![], vec![stays, moves], true),
    ] {
        // Read while nothing had moved, and passed over once it had.
        pass(&mut w, &moved.tree, (&named, &watch), None);
        (w.asm).retry_skipped(&moved.tree, plan, &joins, &|_| None, 1);
        assert_eq!(w.asm.skipped(plan, slot).is_none(), tried);
        let said = pass(&mut w, &here.tree, (&named, &watch), None);
        let until = match named[..] {
            [] => "until a minute has passed or a member joins".to_owned(),
            [one] => format!("until {} is moved or a member joins", show(one)),
            _ => format!("until one of {}, {} is moved", show(stays), show(moves)),
        };
        assert!(said.detail.contains(&until), "{}", said.detail);
        // By the time that has passed only where nothing is named.
        (w.asm).retry_skipped(&w.tree, plan, &joins, &|_| None, later);
        assert_eq!(w.asm.skipped(plan, slot).is_none(), named.is_empty());
        if !named.is_empty() {
            (w.asm).retry_skipped(&moved.tree, plan, &joins, &|_| None, later);
            assert_eq!(w.asm.skipped(plan, slot).is_none(), tried);
        }
    }
    // One part was brought there while another that would do lies in the way: the place is open to that other one.
    let brought = w.bodies[0];
    pass(&mut w, &here.tree, (&[moves], &[moves]), Some(brought));
    let shut = |part| w.asm.skipped_with(plan, slot, part).is_some();
    assert_eq!((shut(brought), shut(moves)), (true, false));
}

/// #6503: two like parts, each lying where the other would be laid down. That a crew of the build has the other one in
/// its hands opens the place to nobody else, whether that one is named or only watched: each is brought once, and then
/// the build says what lies there and lifts neither. In the hands of anybody else it does open the place.
#[test]
fn i6503_two_parts_in_each_others_way_are_each_brought_once() {
    use replica::effects::{Body, Change, ChangeRec, Rest};
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    for is_named in [true, false] {
        let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
        let (plan, slot, crew) = (w.ground, 7, w.crew);
        let (first, other, third) = (w.holders[0], w.asm.held[&crew], w.stranger);
        let joins = std::collections::BTreeSet::from([w.bodies[0]]);
        let pass = |asm: &mut Assembly, tree: &Tree, brought, named: Id, watch: Watched| {
            let reason = Stated {
                refusal: refusal("carry.unbalanced", "it would tip".to_owned()),
                tested: Some(Tested::AtRest {
                    thing: Some(named),
                    loose: true,
                }),
            };
            let lies = (&[named][..], watch, Some(brought));
            asm.skip_lying(tree, (plan, slot), reason, joins.clone(), lies, 0)
        };
        let open = |asm: &mut Assembly, tree: &Tree| {
            asm.retry_skipped(tree, plan, &joins, &|_| None, 100 * TRIED_AGAIN_AFTER);
            asm.skipped(plan, slot).is_none()
        };
        // The other as it lay there, before a crew took it up.
        let lay = Some((Some(w.ground), None, Vec3::ZERO, Quat::IDENTITY));
        let watch = vec![(other, lay), (third, rested(&w.tree, third))];
        let named = if is_named { other } else { third };
        pass(&mut w.asm, &w.tree, first, named, watch.clone());
        assert!(open(&mut w.asm, &w.tree), "a crew of no build has it");
        let goal = ChangeRec {
            change: Change::Set {
                node: crew,
                field: sim::activity::carry::F_GOAL,
                to: replica::encode::Value::Array(vec![
                    plan.to_value(),
                    replica::encode::Value::Uint(slot),
                ]),
                by: None,
            },
            rest: Rest::new(),
        };
        let goal = (crew, Audience::Everyone, Body::Changes(vec![goal]));
        (w.asm.seating.write(&mut w.tree, w.now, vec![goal])).expect("the goal");
        pass(&mut w.asm, &w.tree, first, named, watch);
        assert!(!open(&mut w.asm, &w.tree), "a crew of this build has it");
        let shut = |asm: &Assembly, part| asm.skipped_with(plan, slot, part).is_some();
        assert_eq!((shut(&w.asm, first), shut(&w.asm, other)), (true, false));
        // It would tip there too, for the first lies there.
        let watch = vec![(first, rested(&w.tree, first))];
        let said = pass(&mut w.asm, &w.tree, other, first, watch);
        let until = format!("until {} is moved or a member joins", show(first));
        assert!(said.detail.contains(&until), "{}", said.detail);
        assert!(!open(&mut w.asm, &w.tree), "nothing has moved");
        assert_eq!((shut(&w.asm, first), shut(&w.asm, other)), (true, true));
    }
}

/// #11082: two like parts, each brought once to a place where the other lay in its way. One then goes into another
/// place of the plan: the place is open to the one that is left, which nobody else may be there to bring.
#[test]
fn i11082_of_two_parts_in_each_others_way_the_one_left_is_brought_again() {
    let world = |rests| {
        let at = Vec3::new(8_000_000, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], rests)
    };
    // The same things: in the second the other one is in a place of the plan.
    let (mut w, then) = (world(Rests::Floor), world(Rests::Slot));
    let (plan, slot, first, other) = (w.holders[0], 1, w.bodies[1], w.stranger);
    assert_eq!((plan, other), (then.holders[0], then.stranger));
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    for (brought, lies) in [(first, other), (other, first)] {
        let reason = Stated {
            refusal: refusal("carry.unbalanced", "it would tip".to_owned()),
            tested: Some(Tested::AtRest {
                thing: Some(lies),
                loose: true,
            }),
        };
        let watch = vec![(lies, rested(&w.tree, lies))];
        let lies = (&[lies][..], watch, Some(brought));
        (w.asm).skip_lying(&w.tree, (plan, slot), reason, joins.clone(), lies, 0);
    }
    let mut shut = |tree: &Tree| {
        (w.asm).retry_skipped(tree, plan, &joins, &|_| None, TRIED_AGAIN_AFTER);
        [first, other].map(|part| w.asm.skipped_with(plan, slot, part).is_some())
    };
    assert_eq!(shut(&w.tree), [true, true], "each was brought");
    assert_eq!(shut(&then.tree), [false, true], "the one left goes in");
}

/// #9242: two places passed over until a thing is moved, and nothing else to go on with. One of them is tried again a
/// minute on, then the other, then each after two: never both at once, and at once when the thing is moved. A place
/// that waits for another is not among them.
#[test]
fn i9242_with_nothing_else_to_do_one_place_after_the_other_is_tried_again() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    let (mut w, moved) = (world(8_000_000), world(8_100_000));
    let (plan, thing) = (w.ground, w.holders[0]);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    let open = std::collections::BTreeSet::from([2, 7]);
    let passed = |w: &mut PutWorld, slot, now| {
        let reason = Stated {
            refusal: refusal("carry.unbalanced", "it would tip".to_owned()),
            tested: Some(Tested::AtRest {
                thing: Some(thing),
                loose: true,
            }),
        };
        let lies = (&[thing][..], vec![(thing, rested(&w.tree, thing))], None);
        (w.asm).skip_lying(&w.tree, (plan, slot), reason, joins.clone(), lies, now)
    };
    let shut = |w: &PutWorld| [2, 7].map(|slot| w.asm.skipped(plan, slot).is_some());
    for slot in [2, 7, 9] {
        passed(&mut w, slot, 0);
    }
    let mut now = 0;
    for (slot, minutes) in [(2, 1), (7, 1), (2, 2), (7, 2), (2, 4)] {
        let said = w.asm.goes_by_time(plan, &open, now).expect("one of them");
        let until = match minutes {
            1 => "or a member joins, or a minute has passed: it".to_owned(),
            m => format!("or a member joins, or {m} minutes have passed: it"),
        };
        assert!(said.detail.contains(&until), "{}", said.detail);
        assert_eq!(w.asm.skipped(plan, slot).map(|s| &s.refusal), Some(&said));
        assert_eq!(w.asm.goes_by_time(plan, &open, now), None, "one at a time");
        now += minutes * TRIED_AGAIN_AFTER;
        (w.asm).retry_skipped(&w.tree, plan, &joins, &|_| None, now - 1);
        assert_eq!(shut(&w), [true, true], "not sooner");
        (w.asm).retry_skipped(&w.tree, plan, &joins, &|_| None, now);
        assert_eq!(shut(&w), [slot != 2, slot != 7]);
        passed(&mut w, slot, now);
    }
    assert!(w.asm.skipped(plan, 9).is_some());
    (w.asm).retry_skipped(&moved.tree, plan, &joins, &|_| None, now);
    assert_eq!(shut(&w), [false, false], "the thing has moved");
    // What changed starts the count again.
    passed(&mut w, 2, now);
    let said = w.asm.goes_by_time(plan, &open, now).expect("the one");
    assert!(said.detail.contains("or a minute has passed"));
}

/// #9242: `thing` gets the boxes of `w`'s frame where it stands, but the last `less`.
fn gets_boxes(w: &mut PutWorld, thing: Id, less: usize) {
    use replica::effects::{Body, Change, ChangeRec, Rest};
    let field = sim::ground::scene::F_SOLIDS;
    let part = w.tree.handle(w.asm.held[&w.crew]).unwrap();
    let boxes = w.tree.node(part).unwrap().fields()[&field].clone();
    let replica::encode::Value::Array(mut boxes) = boxes else {
        panic!("boxes: {boxes:?}")
    };
    boxes.truncate(boxes.len() - less);
    let made = ChangeRec {
        change: Change::Set {
            node: thing,
            field,
            to: replica::encode::Value::Array(boxes),
            by: None,
        },
        rest: Rest::new(),
    };
    let made = (thing, Audience::Everyone, Body::Changes(vec![made]));
    (w.asm.seating.write(&mut w.tree, w.now, vec![made])).expect("its boxes");
}

/// #9242: something nobody can carry is in the way and is named. The place is not tried again for the time that
/// passes, also not where others wait for it or its crew got no further, and the build says who can do something. Once
/// that thing has another shape it is, at the next look a minute on; once it is moved, at once. A thing somebody can
/// carry goes by the clock, and so does one that could not be named: of that one nobody says who can carry it.
#[test]
fn i9242_what_nobody_can_carry_is_looked_at_and_no_part_is_lifted_for_it() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    let (plan, slot) = (world(0).ground, 7);
    let minute = TRIED_AGAIN_AFTER;
    let open = std::collections::BTreeSet::from([slot]);
    let cases = [(true, false), (true, true), (false, false), (false, true)];
    for ((named, loose), (awaited, timed)) in cases
        .into_iter()
        .flat_map(|c| [(false, false), (true, false), (false, true)].map(|by| (c, by)))
    {
        let why = format!("{named} {loose} {awaited} {timed}");
        let (mut w, moved) = (world(8_000_000), world(8_100_000));
        let thing = w.holders[0];
        let joins = std::collections::BTreeSet::from([w.bodies[0]]);
        let pass = |w: &mut PutWorld| {
            let reason = Stated {
                refusal: refusal("carry-load-blocked", "no way".to_owned()),
                tested: Some(Tested::AtRest {
                    thing: named.then_some(thing),
                    loose,
                }),
            };
            let about = About::new(&w.tree, w.crew, [thing], Vec::new(), 0);
            let about = about.before(awaited);
            let about = if timed { about.timed() } else { about };
            (w.asm).skip_no_way(&w.tree, (plan, slot), reason, joins.clone(), None, about)
        };
        let shut = |asm: &mut Assembly, tree: &Tree, now| {
            asm.retry_skipped(tree, plan, &joins, &|_| None, now);
            asm.skipped(plan, slot).is_some()
        };
        let fixed = named && !loose;
        let said = pass(&mut w).detail;
        let creator = said.contains("the world's creator can move");
        assert_eq!(creator, fixed, "{why}: {said}");
        let clock = said.contains("until a minute has passed")
            || said.contains("is moved, a minute has passed");
        assert_eq!(clock, !fixed && (awaited || timed), "{why}: {said}");
        let alone = !fixed && !clock;
        assert_eq!(w.asm.has_untimed(plan), alone, "{why}");
        assert_eq!(w.asm.goes_by_time(plan, &open, 0).is_some(), alone, "{why}");
        assert_eq!(shut(&mut w.asm, &w.tree, 100 * minute), fixed, "{why}");
        if !fixed {
            continue;
        }
        // It gets boxes where it stands: they are looked at a minute on.
        pass(&mut w);
        gets_boxes(&mut w, thing, 0);
        assert!(shut(&mut w.asm, &w.tree, minute - 1));
        assert!(!shut(&mut w.asm, &w.tree, minute));
        // Nothing came of it: for another such change a part is lifted two minutes on, and for a move at once.
        pass(&mut w);
        assert!(!shut(&mut w.asm, &moved.tree, TRIED_AFTER_A_MOVE));
        w.asm.rounds.insert((plan, slot), 1);
        pass(&mut w);
        gets_boxes(&mut w, thing, 1);
        assert!(shut(&mut w.asm, &w.tree, 2 * minute - 1));
        assert!(!shut(&mut w.asm, &w.tree, 2 * minute));
        // However often that was so, it is looked at every minute.
        w.asm.rounds.insert((plan, slot), 5);
        pass(&mut w);
        assert!(shut(&mut w.asm, &w.tree, 30 * minute));
        gets_boxes(&mut w, thing, 0);
        assert!(!shut(&mut w.asm, &w.tree, 31 * minute));
    }
}

/// #9242: an assembly that stands is in the way. The parts in it could be carried, each by itself, and so it reads as
/// loose: nobody carries it off, however its place came to be passed over. One that is carried with what is in it, as a
/// shelf is, may be carried off. Before, a part was lifted against the assembly again and again.
#[test]
fn i9242_a_things_own_kind_says_whether_it_can_be_carried_off() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    // (the crew holds its frame in a place of its own)
    let (plan, slot, stands, part) = (w.ground, 7, w.crew, w.asm.held[&w.crew]);
    assert_eq!(filled(&w.tree, stands), 1);
    let kind = |id| {
        let node = w.tree.node(w.tree.handle(id).unwrap()).unwrap();
        replica::world_model::plain(node.kind().as_str()).to_owned()
    };
    let (own, its) = (kind(stands), kind(part));
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    for shelf in [false, true] {
        let kinds = BTreeMap::from([(its.clone(), true), (own.clone(), shelf)]);
        w.tree.set_carried_kinds(kinds);
        assert_eq!(can_be_carried(&w.tree, stands), shelf);
        for no_way in [false, true] {
            let tested = Some(Tested::AtRest {
                thing: Some(stands),
                loose: true,
            });
            let reason = Stated {
                refusal: refusal("carry-load-blocked", "no way".to_owned()),
                tested,
            };
            let (tree, place, all) = (&w.tree, (plan, slot), joins.clone());
            let said = if no_way {
                let about = About::new(tree, w.bodies[1], [stands], Vec::new(), 0);
                (w.asm).skip_no_way(tree, place, reason, all, None, about)
            } else {
                (w.asm).skip(tree, place, reason, all, None, 0)
            };
            let creator = said.detail.contains("the world's creator can move");
            assert_eq!(creator, !shelf, "{no_way}: {}", said.detail);
            assert_eq!(w.asm.has_untimed(plan), shelf, "{no_way}");
        }
    }
}

/// #9242: no way was found, and nothing is named. Where the search tried all there is and nobody can carry anything about
/// the way, no part is lifted again for the time that has passed. It is where the search was cut short, where
/// something there can be carried, and where somebody stands there holding something.
#[test]
fn i9242_where_all_was_tried_among_what_nobody_can_carry_no_clock_lifts() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot, thing, other) = (w.ground, 7, w.holders[0], w.crew);
    let kind = |id| {
        let node = w.tree.node(w.tree.handle(id).unwrap()).unwrap();
        replica::world_model::plain(node.kind().as_str()).to_owned()
    };
    let other = (other, kind(other));
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    let open = std::collections::BTreeSet::from([slot]);
    let (all, cut) = ("carry-load-blocked", "carry-unproven");
    for (name, carried, holds, fixed) in [
        (all, false, false, true),
        (cut, false, false, false),
        (all, true, false, false),
        (all, false, true, false),
    ] {
        w.tree
            .set_carried_kinds(BTreeMap::from([(other.1.clone(), carried)]));
        for awaited in [false, true] {
            let why = format!("{name} {carried} {holds} {awaited}");
            let reason = Stated {
                refusal: refusal(name, "no way".to_owned()),
                tested: Some(Tested::AtRest {
                    thing: None,
                    loose: false,
                }),
            };
            let stand = holds.then_some((w.bodies[1], at)).into_iter().collect();
            let about = About::new(&w.tree, w.bodies[0], [thing, other.0], stand, 0);
            let (about, place) = (about.before(awaited), (plan, slot));
            (w.asm).skip_no_way(&w.tree, place, reason, joins.clone(), None, about);
            w.asm.goes_by_time(plan, &open, 0);
            let still = |_: Id| Some(at);
            (w.asm).retry_skipped(&w.tree, plan, &joins, &still, 100 * TRIED_AGAIN_AFTER);
            assert_eq!(w.asm.skipped(plan, slot).is_some(), fixed, "{why}");
        }
    }
}

/// #9242: what nobody can carry is named, and beside it, or on the other side of the place, lies something that somebody
/// can: moving that may do, so it isn't only what stands fixed that is waited for.
#[test]
fn i9242_one_thing_there_that_can_be_carried_is_enough_to_go_by_the_clock() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot, thing, other) = (w.ground, 7, w.holders[0], w.crew);
    let kind = |id| {
        let node = w.tree.node(w.tree.handle(id).unwrap()).unwrap();
        replica::world_model::plain(node.kind().as_str()).to_owned()
    };
    let other_kind = kind(other);
    assert_ne!(kind(thing), other_kind);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    for carried in [false, true] {
        w.tree
            .set_carried_kinds(BTreeMap::from([(other_kind.clone(), carried)]));
        let reason = Stated {
            refusal: refusal("carry.unbalanced", "it would tip".to_owned()),
            tested: Some(Tested::AtRest {
                thing: Some(thing),
                loose: false,
            }),
        };
        let watch = [thing, other].map(|t| (t, rested(&w.tree, t))).to_vec();
        let lies = (&[thing][..], watch, None);
        (w.asm).skip_lying(&w.tree, (plan, slot), reason, joins.clone(), lies, 0);
        assert_eq!(w.asm.has_untimed(plan), carried);
    }
}

/// #9242: what is being built is in the way itself: tried again after 1, 2 and 4 minutes, and at once when it holds
/// another part or one fewer. A part in its place there has no clock at all.
#[test]
fn i9242_what_is_being_built_is_tried_again_less_and_less_often_or_once_it_changes() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    // (the crew stands for an assembly, with one part in a place of it)
    let (plan, part, slot) = (w.crew, w.asm.held[&w.crew], 9);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    let pass = |w: &mut PutWorld, thing, now| {
        // (a part can be carried by itself, and so it is said)
        let tested = Some(Tested::AtRest {
            thing: Some(thing),
            loose: thing == part,
        });
        let reason = Stated {
            refusal: refusal("part.out-of-reach", "no way in".to_owned()),
            tested,
        };
        let all = joins.clone();
        (w.asm).skip(&w.tree, (plan, slot), reason, all, None, now)
    };
    let shut = |w: &mut PutWorld, now| {
        (w.asm).retry_skipped(&w.tree, plan, &joins, &|_| None, now);
        w.asm.skipped(plan, slot).is_some()
    };
    let mut now = 0;
    for minutes in [1, 2, 4] {
        let said = pass(&mut w, plan, now).detail;
        let time = match minutes {
            1 => "until a minute has passed or a member joins".to_owned(),
            m => format!("until {m} minutes have passed or a member joins"),
        };
        assert!(said.contains(&time), "{said}");
        // Where it is for longer for another reason, it says that number and no other.
        if minutes == 2 {
            let longer = w.asm.passed_for((plan, slot), 3, now).unwrap().detail;
            assert_eq!(longer, said.replace("2 minutes", "3 minutes"));
            pass(&mut w, plan, now);
        }
        now += minutes * TRIED_AGAIN_AFTER;
        assert!(shut(&mut w, now - 1));
        assert!(!shut(&mut w, now));
    }
    for thing in [plan, part] {
        let said = pass(&mut w, thing, now).detail;
        assert!(!said.contains("is moved"), "{said}");
        assert_eq!(shut(&mut w, now + 100 * TRIED_AGAIN_AFTER), thing == part);
        pass(&mut w, thing, now);
        // One part fewer than it held as the place was passed over.
        let passed = w.asm.skipped.get_mut(&(plan, slot)).unwrap();
        passed.own = passed.own.map(|held| held + 1);
        assert!(!shut(&mut w, now + 1));
    }
    // The same of a place with no way to it that others wait for.
    for thing in [plan, part] {
        let mut about = About::new(&w.tree, w.bodies[1], [thing], Vec::new(), now);
        about.awaited = true;
        let reason = Stated {
            refusal: refusal("carry-load-blocked", "no way".to_owned()),
            tested: Some(Tested::AtRest {
                thing: Some(thing),
                loose: thing == part,
            }),
        };
        let (place, all) = ((plan, slot), joins.clone());
        let said = (w.asm).skip_no_way(&w.tree, place, reason, all, None, about);
        assert!(!said.detail.contains("is moved"), "{}", said.detail);
        assert_eq!(said.detail.contains(" passed, "), thing == plan);
    }
}

/// #9242: those who build are not told to move a part that is in its place in what they build. Of what is in a place
/// elsewhere they are told what it stands in.
#[test]
fn i9242_nobody_is_told_to_move_a_part_that_is_in_its_place() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    // (the crew stands for an assembly, with one part in a place of it)
    let (plan, part, lies) = (w.crew, w.asm.held[&w.crew], w.holders[0]);
    let node = w.tree.node(w.tree.handle(part).unwrap()).unwrap();
    let its = replica::world_model::plain(node.kind().as_str()).to_owned();
    let told_in = |tree: &Tree, plan, thing, loose| {
        let thing = Some(thing);
        match to_move(tree, plan, Some(Tested::AtRest { thing, loose })) {
            Some(Tested::AtRest { thing, loose }) => (thing, loose),
            other => panic!("{other:?}"),
        }
    };
    let told = |plan, thing, loose| told_in(&w.tree, plan, thing, loose);
    assert_eq!(told(plan, part, true), (None, false));
    assert_eq!(told(plan, plan, false), (None, false));
    assert_eq!(told(w.ground, part, false), (Some(plan), false));
    assert_eq!(told(plan, lies, true), (Some(lies), true));
    assert_eq!(told(plan, lies, false), (Some(lies), false));
    // One that is carried is taken out of its place elsewhere by itself.
    w.tree.set_carried_kinds(BTreeMap::from([(its, true)]));
    let taken = told_in(&w.tree, w.ground, part, true);
    assert_eq!(taken, (Some(part), true));
}

/// #9242: a part was set down on the way twice for what nobody can carry. It is not lifted again for the time that
/// passes, but once that has moved. What is being built itself is tried again a minute on (#11020).
#[test]
fn i9242_a_part_set_down_twice_for_what_stands_there_is_not_lifted_by_the_clock() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (thing, slot) = (w.holders[0], 7);
    gets_boxes(&mut w, thing, 0);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    for (plan, by_clock) in [(w.bodies[1], false), (thing, true)] {
        for now in 0..2 {
            let why = ("souls:carry-blocked", Some(thing));
            (w.asm).fell_short(&w.tree, (plan, slot), why, joins.clone(), now);
        }
        let said = w.asm.skipped(plan, slot).expect("passed over");
        let said = said.refusal.detail.clone();
        assert_eq!(said.contains("a minute has passed"), by_clock, "{said}");
        let creator = said.contains("the world's creator can move");
        assert_eq!(creator, !by_clock, "{said}");
        let much_later = 100 * TRIED_AGAIN_AFTER;
        (w.asm).retry_skipped(&w.tree, plan, &joins, &|_| None, much_later);
        assert_eq!(w.asm.skipped(plan, slot).is_none(), by_clock);
    }
}

/// #9242: a part its own build's crew put back where it lay, a little off, has not moved: the place it lies in the way
/// of stays shut. Moved so by anybody else, or put elsewhere by that crew, it has.
#[test]
fn i9242_a_part_put_back_where_it_lay_opens_no_place() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    for (off, ours, opens) in [
        (50_000, true, false),
        (50_000, false, true),
        (300_000, true, true),
    ] {
        let (mut w, then) = (world(8_000_000), world(8_000_000 + off));
        let (plan, thing) = (w.ground, w.holders[0]);
        let joins = std::collections::BTreeSet::from([w.bodies[0]]);
        let reason = Stated {
            refusal: refusal("carry.unbalanced", "it would tip".to_owned()),
            tested: Some(Tested::AtRest {
                thing: Some(thing),
                loose: true,
            }),
        };
        let lies = (&[thing][..], vec![(thing, rested(&w.tree, thing))], None);
        (w.asm).skip_lying(&w.tree, (plan, 7), reason, joins.clone(), lies, 0);
        if ours {
            w.asm.lifted(plan, thing);
        }
        (w.asm).retry_skipped(&then.tree, plan, &joins, &|_| None, 1);
        let open = w.asm.skipped(plan, 7).is_none();
        assert_eq!(open, opens, "{off} µm off, by its own crew: {ours}");
    }
}

#[test]
fn i9242_carriers_each_keep_their_own_progress_toward_their_place() {
    let mut mint = Minter::new(replica::ids::Scope([0x59; 16]));
    let (back, side) = (mint.mint().unwrap(), mint.mint().unwrap());
    let mut watch = Settling::default();
    let mut at = |now, gaps: &[(Id, i64)]| watch.observe(gaps, 100_000, now);
    assert_eq!(at(0, &[(side, 300_000)]), Some((side, 0)));
    assert_eq!(at(5, &[(back, 500_000), (side, 450_000)]), Some((side, 5)));
    assert_eq!(
        at(29, &[(back, 400_000), (side, 201_000)]),
        Some((side, 29))
    );
    assert_eq!(
        at(30, &[(back, 400_000), (side, 201_000)]),
        Some((side, 30))
    );
    assert_eq!(at(31, &[(back, 400_000), (side, 200_000)]), Some((back, 2)));
    assert_eq!(at(32, &[(side, 200_000)]), Some((side, 1)));
    assert_eq!(at(33, &[]), None);
}

#[test]
fn i9242_only_a_put_blocked_by_the_same_body_continues_the_wait() {
    let mut w = PutWorld::resting(
        sim::ground::scene::GROUND,
        Vec3::new(8_000_000, 0, 3_000_000),
        [1_000_000, 0],
        Rests::Floor,
    );
    let crew = w.ground;
    let [mover, body] = w.bodies;
    for (id, pos, continues) in [
        (body, Vec3::ZERO, true),
        (mover, Vec3::ZERO, false),
        (body, Vec3::new(MOVED_OFF, 0, 0), false),
    ] {
        let asm = &mut w.asm;
        asm.unstalled(crew);
        asm.settling(crew, &[(mover, crew, 300_000, Vec3::ZERO)], 100_000, 0);
        asm.say_short(
            crew,
            mover,
            Some((body, Vec3::ZERO)),
            way_blocked(None, String::new()),
        );
        let tested = Some(Tested::Body(id));
        let cause = Stall::of(tested);
        let sec = 1_000_000;
        assert!(!asm.stalls(crew, 8 * sec, cause, 900_000, 50_000));
        assert!(!asm.after_follow(crew, tested, |_| Some(pos), 30 * sec, 8 * sec));
        assert!(!asm.stalls(crew, 30 * sec - 1, cause, 900_000, 50_000));
        assert_eq!(
            asm.stalls(crew, 30 * sec, cause, 900_000, 50_000),
            continues
        );
    }
}

#[test]
fn i9242_a_follow_that_failed_before_the_notice_keeps_its_time() {
    let mut w = PutWorld::resting(
        sim::ground::scene::GROUND,
        Vec3::new(8_000_000, 0, 3_000_000),
        [1_000_000, 0],
        Rests::Floor,
    );
    let crew = w.ground;
    let [mover, body] = w.bodies;
    let asm = &mut w.asm;
    let sec = 1_000_000;
    for (failed, seen, put, continues) in [
        (true, Some(body), body, true),
        (false, Some(body), body, false),
        (true, None, body, false),
        (true, Some(body), mover, false),
    ] {
        asm.unstalled(crew);
        asm.settling(
            crew,
            &[(mover, crew, 300_000, Vec3::ZERO)],
            100_000,
            2 * sec,
        );
        let ended = |b, o| failed && (b, o) == (mover, crew);
        asm.failed_follow(crew, ended, |_, _| seen.map(|id| (id, Vec3::ZERO)));
        asm.failed_follow(crew, ended, |_, _| panic!("already checked"));
        let tested = Some(Tested::Body(put));
        let cause = Stall::of(tested);
        assert!(!asm.stalls(crew, 5 * sec, cause, 900_000, 50_000));
        assert!(!asm.after_follow(crew, tested, |_| Some(Vec3::ZERO), 30 * sec, 5 * sec));
        assert!(!asm.stalls(crew, 32 * sec - 1, cause, 900_000, 50_000));
        assert_eq!(
            asm.stalls(crew, 32 * sec, cause, 900_000, 50_000),
            continues
        );
        let other = Stall::of(Some(Tested::Body(mover)));
        assert!(!asm.stalls(crew, 65 * sec - 1, other, 900_000, 50_000));
        assert!(asm.stalls(crew, 65 * sec, other, 900_000, 50_000));
    }
}

/// #9202: a part the world sets down on its way to a place passes the place over from the second time on, whichever
/// thing it met, with that cause as the reason; a minute, that thing's move or a new member has it tried again. One
/// more failure then passes it over at once, and a filled place ends the count.
#[test]
fn a_part_set_down_twice_on_its_way_passes_its_place_over_with_the_cause() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (thing, plan, slot) = (w.holders[0], w.ground, 7);
    let [a, _] = w.bodies;
    let why = "souls:carry-blocked";
    let short = |w: &mut PutWorld, met, now| {
        w.asm
            .fell_short(&w.tree, (plan, slot), (why, met), [a].into(), now);
    };
    short(&mut w, Some(thing), 0);
    assert!(w.asm.skipped(plan, slot).is_none(), "once may be chance");
    short(&mut w, Some(thing), 1);
    let said = w.asm.skipped(plan, slot).expect("passed over").clone();
    assert_eq!(said.refusal.name, why);
    let until = format!("until {} is moved, a minute has passed or", show(thing));
    let met = format!("set down on the way: it met {}", show(thing));
    for words in [until, met] {
        assert!(said.refusal.detail.contains(&words), "{said:?}");
    }
    assert!(matches!(
        said.tested,
        Some(Tested::AtRest { thing: Some(t), .. }) if t == thing
    ));
    let again = |w: &mut PutWorld, now| {
        w.asm
            .retry_skipped(&w.tree, plan, &[a].into(), &|_| None, now);
        w.asm.skipped(plan, slot).is_none()
    };
    assert!(!again(&mut w, TRIED_AGAIN_AFTER));
    assert!(again(&mut w, 1 + TRIED_AGAIN_AFTER), "a minute has passed");
    short(&mut w, Some(plan), 2 * TRIED_AGAIN_AFTER);
    let said = w
        .asm
        .skipped(plan, slot)
        .expect("passed over again")
        .clone();
    let words = &said.refusal.detail;
    assert!(
        words.contains("until a minute has passed or a member joins:"),
        "{words}"
    );
    assert!(
        words.ends_with(&format!("it met {}", show(plan))),
        "{words}"
    );
    assert!(again(&mut w, 3 * TRIED_AGAIN_AFTER), "a minute has passed");
    short(&mut w, None, 4 * TRIED_AGAIN_AFTER);
    let said = w.asm.skipped(plan, slot).expect("passed over again");
    assert_eq!(said.tested, None, "it names nothing it does not know");
    assert!(
        said.refusal
            .detail
            .ends_with("lifted for it 4 times and set down on the way")
    );
}

#[test]
fn i9202_an_anonymous_landing_refusal_still_belongs_to_its_crew() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let [a, b] = w.bodies;
    let why = refusal(
        "member.place-unreachable",
        "a carrier could not reach its working place",
    );
    w.asm.keep_stated(
        a,
        Stated {
            refusal: why.clone(),
            tested: Some(Tested::Body(b)),
        },
    );
    assert_eq!(w.asm.tested(a, &why), Some(Tested::Body(b)));
    w.asm.keep_stated(a, why.clone().into());
    assert_eq!(w.asm.tested(a, &why), None);
    assert!(w.asm.stated_by(a, &why));
    assert!(!w.asm.stated_by(b, &why));
    assert!(
        !w.asm
            .stated_by(a, &refusal(why.name, "a different refusal"))
    );
    w.asm.keep_stated(b, why.clone().into());
    w.asm.unstate(a);
    assert!(!w.asm.stated_by(a, &why));
    assert!(w.asm.stated_by(b, &why));
    w.asm.ended(b);
    assert!(!w.asm.stated_by(b, &why));
}

#[test]
fn i9202_equal_reports_are_scoped_to_their_own_plan() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let [a, b] = w.bodies;
    let [first, second] = [w.ground, w.holders[0]];
    let one = |w: &mut PutWorld, plan, who| {
        w.asm.fell_short(
            &w.tree,
            (plan, 7),
            ("souls:carriers-apart", None),
            [who].into(),
            1,
        )
    };
    assert!(one(&mut w, first, a).is_none());
    assert!(one(&mut w, second, b).is_none());
    let why = one(&mut w, first, b).unwrap().refusal;
    assert!(w.asm.skipped_for(second, &why).is_none());
    assert_eq!(one(&mut w, second, a).unwrap().refusal, why);
    w.asm
        .retry_skipped(&w.tree, first, &[a, b].into(), &|_| None, 2);
    assert!(w.asm.skipped_for(first, &why).is_none());
    assert_eq!(w.asm.skipped_for(second, &why).unwrap().0, 7);
}

#[test]
fn i9202_counts_the_place_across_crews_until_filled() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let make = |p, rests| PutWorld::resting(sim::ground::scene::GROUND, p, [1_000_000, 0], rests);
    let mut w = make(at, Rests::Floor);
    let moved = make(Vec3::new(at.x + 100_000, 0, at.z), Rests::Floor);
    let filled = make(at, Rests::Slot);
    let [a, b] = w.bodies;
    let plan = w.holders[0];
    let place = (plan, 7);
    assert!(in_slot(&w.tree, plan, 7).is_none());
    assert!(in_slot(&filled.tree, plan, 7).is_some());
    let why = ("souls:carry-blocked", Some(plan));
    let fail = |w: &mut PutWorld, who| w.asm.fell_short(&w.tree, place, why, [who].into(), 1);
    fail(&mut w, a);
    w.asm.fell_short(&w.tree, (w.ground, 7), why, [b].into(), 1);
    assert!(w.asm.skipped(plan, 7).is_none());
    fail(&mut w, b);
    w.asm
        .retry_skipped(&w.tree, plan, &[b].into(), &|_| None, 2);
    assert!(w.asm.skipped(plan, 7).is_some());
    w.asm
        .retry_skipped(&moved.tree, plan, &[b].into(), &|_| None, 3);
    assert!(w.asm.skipped(plan, 7).is_none());
    fail(&mut w, b);
    assert!(w.asm.skipped(plan, 7).is_some());
    w.asm.ended(b);
    w.asm.reset_filled(&filled.tree);
    assert!(w.asm.skipped(plan, 7).is_none());
    w.asm.reset_filled(&w.tree);
    // Neither the original crew nor a retry observed the filling.
    assert!(w.asm.set_downs.contains_key(&(w.ground, 7)));
    fail(&mut w, a);
    assert!(
        w.asm.skipped(plan, 7).is_none(),
        "the refilled place starts again"
    );
    assert!(w.asm.skipped(w.ground, 7).is_none());
}

/// #8717 part 1b, the count: ten seconds from the first refusal for what is at rest; a crew that keeps coming
/// nearer its place is never interrupted, however long it takes; coming back to where it has been, another refusal
/// of the same cause, or a pass with no put asked does not start it again; another cause does.
#[test]
fn a_stalled_crew_is_counted_from_its_first_refusal_and_again_only_when_nearer() {
    let mut asm = Stalls::default();
    let mut mint = Minter::new(replica::ids::Scope([0x59; 16]));
    let crew = mint.mint().expect("an id");
    let at_rest = (Stall::AtRest, STALLED_AT_REST);
    let (s, spot) = (1_000_000, 50_000);
    // Refused at 3 m, and again every second where it stands: up at ten seconds, not before.
    for t in 0..10 {
        assert!(!asm.refused(crew, t * s, at_rest, 3_000_000, spot), "{t} s");
    }
    assert!(asm.refused(crew, 10 * s, at_rest, 3_000_000, spot));
    // A slow crew: 100 mm nearer every nine seconds over four and a half minutes, never interrupted.
    let slow = mint.mint().expect("an id");
    for k in 0..30 {
        let far = 3_000_000 - k * 100_000;
        assert!(
            !asm.refused(slow, k * 9 * s, at_rest, far, spot),
            "walk {k}"
        );
        assert!(!asm.refused(slow, k * 9 * s + 8 * s, at_rest, far, spot));
    }
    // Back to where it has been, and no nearer than its least by more than a spot: the count runs on.
    let back = mint.mint().expect("an id");
    assert!(!asm.refused(back, 0, at_rest, 2_000_000, spot));
    assert!(!asm.refused(back, 4 * s, at_rest, 2_500_000, spot));
    assert!(!asm.refused(back, 8 * s, at_rest, 2_000_000 - spot, spot));
    assert!(asm.refused(back, 10 * s, at_rest, 2_200_000, spot));
    // Another cause starts its own time; the least distance stays.
    let unstated = Stall::of(None);
    assert!(!asm.refused(back, 11 * s, unstated, 2_200_000, spot));
    assert!(!asm.refused(back, 12 * s, at_rest, 2_200_000, spot));
    assert!(!asm.refused(back, 21 * s, at_rest, 2_200_000, spot));
    assert!(asm.refused(back, 22 * s, at_rest, 2_200_000, spot));
    // The crew's end clears it.
    asm.ended(back);
    assert!(!asm.refused(back, 40 * s, at_rest, 2_200_000, spot));
    // Two causes that take turns end a minute after the first refusal, and not when the part came nearer since.
    for nearer_at in [None, Some(30)] {
        let turns = mint.mint().expect("an id");
        let end = nearer_at.unwrap_or(0) + 60;
        for t in 0..end {
            let cause = if t % 2 == 0 { at_rest } else { unstated };
            let far = if nearer_at.is_some_and(|n| t >= n) {
                2_000_000
            } else {
                3_000_000
            };
            assert!(!asm.refused(turns, t * s, cause, far, spot), "{t} s");
        }
        let far = if nearer_at.is_some() {
            2_000_000
        } else {
            3_000_000
        };
        assert!(asm.refused(turns, end * s, at_rest, far, spot));
    }
}

/// #8717: a put let begin and turned back is counted as one refused as asked is. Once its time is up it is asked once
/// more, and given up only when that one is turned back too, for that one's reason and with where the body it names
/// stood then.
#[test]
fn a_put_turned_back_each_time_is_asked_once_more_when_its_time_is_up() {
    let mut mint = Minter::new(replica::ids::Scope([0x5a; 16]));
    let mut id = || mint.mint().expect("an id");
    let (crew, body) = (id(), id());
    let s = 1_000_000;
    let at = Some(Vec3::new(1, 0, 2));
    let why = |tested| Stated {
        refusal: refusal("no-route", "x"),
        tested,
    };
    let post = why(Some(Tested::AtRest {
        thing: None,
        loose: false,
    }));
    let (none, walker) = (why(None), why(Some(Tested::Body(body))));
    // Every six seconds from 5 s: let begin, and turned back a second later.
    let mut asm = Stalls::default();
    for t in (5..65).step_by(6) {
        asm.let_begin(crew, (t - 1) * s);
        asm.turned_back(crew, t * s, none.clone(), None);
        assert_eq!(asm.given_up(crew), None, "{t} s");
    }
    // Its time is up at 65 s, but the put turned back then was asked before.
    asm.let_begin(crew, 64 * s);
    asm.turned_back(crew, 65 * s, none.clone(), None);
    assert_eq!(asm.given_up(crew), None, "not the last one asked");
    asm.let_begin(crew, 66 * s);
    assert_eq!(asm.given_up(crew), None, "asked once more");
    asm.turned_back(crew, 67 * s, walker.clone(), at);
    assert_eq!(asm.given_up(crew), Some((walker.clone(), at)));
    // Its set-down is refused: it is asked again at once, and given up again only when that one is turned back.
    asm.ask_again(crew);
    assert_eq!(asm.given_up(crew), None, "its set-down was refused");
    asm.let_begin(crew, 68 * s);
    asm.turned_back(crew, 69 * s, walker.clone(), at);
    assert_eq!(asm.given_up(crew), Some((walker.clone(), at)));
    asm.ended(crew);
    assert_eq!(asm.given_up(crew), None, "another crew's hands");
    // A post after a passer-by has its own ten seconds, not the passer-by's.
    asm.turned_back(crew, 0, walker, at);
    for t in [15, 24] {
        asm.let_begin(crew, (t - 1) * s);
        asm.turned_back(crew, t * s, post.clone(), None);
        assert_eq!(asm.given_up(crew), None, "{t} s");
    }
    asm.let_begin(crew, 25 * s);
    asm.turned_back(crew, 26 * s, post.clone(), None);
    assert_eq!(asm.given_up(crew), Some((post.clone(), None)));
    // One count: refused as asked for a time, then let begin and turned back.
    let mixed = id();
    for t in 0..10 {
        assert!(!asm.refused(mixed, t * s, Stall::of(post.tested), 3 * s, 50_000));
    }
    asm.let_begin(mixed, 10 * s);
    asm.turned_back(mixed, 11 * s, post.clone(), None);
    assert_eq!(asm.given_up(mixed), Some((post, None)));
}

/// #8717 part 2: a body in the way, and a thing that can be carried away, are counted for a minute, a thing that
/// cannot for ten seconds, and a refusal that states no fact for a minute too: at most a minute over all of them.
#[test]
fn a_body_or_a_thing_that_can_be_carried_away_is_counted_for_a_minute() {
    let mut mint = Minter::new(replica::ids::Scope([0x57; 16]));
    let (body, thing) = (mint.mint().expect("an id"), mint.mint().expect("an id"));
    let body_in_the_way = Some(Tested::Body(body));
    let loose = Some(Tested::AtRest {
        thing: Some(thing),
        loose: true,
    });
    let fixed = Some(Tested::AtRest {
        thing: Some(thing),
        loose: false,
    });
    assert_eq!(
        Stall::of(body_in_the_way),
        (Stall::PutBody(body), STALLED_CLEARABLE)
    );
    assert_eq!(Stall::of(loose), (Stall::Loose, STALLED_CLEARABLE));
    assert_eq!(Stall::of(fixed), (Stall::AtRest, STALLED_AT_REST));
    assert_eq!(Stall::of(None), (Stall::Unstated, STALLED_CLEARABLE));
    let (s, spot) = (1_000_000, 50_000);
    for tested in [body_in_the_way, loose, None] {
        let mut asm = Stalls::default();
        let crew = mint.mint().expect("an id");
        for t in 0..60 {
            assert!(
                !asm.refused(crew, t * s, Stall::of(tested), 3_000_000, spot),
                "{tested:?}: {t} s"
            );
        }
        assert!(asm.refused(crew, 60 * s, Stall::of(tested), 3_000_000, spot));
    }
    // A thing that can be carried away for 30 s, then a body: a minute in all, not a minute more.
    let mut asm = Stalls::default();
    let crew = mint.mint().expect("an id");
    for t in 0..30 {
        assert!(!asm.refused(crew, t * s, Stall::of(loose), 3_000_000, spot));
    }
    for t in 30..60 {
        assert!(
            !asm.refused(crew, t * s, Stall::of(body_in_the_way), 3_000_000, spot),
            "{t} s"
        );
    }
    assert!(asm.refused(crew, 60 * s, Stall::of(body_in_the_way), 3_000_000, spot));
}

#[test]
fn i9363_a_floor_wait_does_not_pass_to_a_replacement_or_follow_the_sheet() {
    let world = |x| {
        PutWorld::resting(
            sim::ground::scene::GROUND,
            Vec3::new(x, 0, 3_000_000),
            [1_000_000, 0],
            Rests::Floor,
        )
    };
    let (mut w, moved) = (world(8_000_000), world(8_100_000));
    let place = (w.ground, 13);
    let stock = w.holders[0];
    let members = w.acts.everyone(w.crew).unwrap();
    assert_eq!(members.len(), 2);
    let joins = members.iter().map(|m| m.intent).collect();
    let reason = Stated {
        refusal: refusal("part.stood-on", String::new()),
        tested: Some(Tested::Body(w.stranger)),
    };
    w.asm
        .skip(&w.tree, place, reason, joins, Some(Vec3::ZERO), 0);
    assert!(
        w.asm
            .occupied_floors(&w.tree, w.crew, w.ground, members)
            .next()
            .is_none()
    );
    w.asm.keep_floor(&w.tree, place, w.crew, stock);
    let fact = |tree: &Tree, parent, hands: &[replica::activity::Member]| {
        w.asm.occupied_floors(tree, parent, w.ground, hands).next()
    };
    assert_eq!(
        fact(&w.tree, w.crew, members),
        Some((13, stock, w.stranger, TRIED_AGAIN_AFTER))
    );
    assert_eq!(fact(&w.tree, w.stranger, members), None);
    assert_eq!(fact(&w.tree, w.crew, &members[..1]), None);
    let mut replacement = members.to_vec();
    replacement[0].intent = w.stranger;
    assert_eq!(fact(&w.tree, w.crew, &replacement), None);
    assert_eq!(fact(&moved.tree, w.crew, members), None);
}

/// #8717 part 2: a place passed over for a body says it waits for that body to move, and keeps where it stood.
#[test]
fn a_place_passed_over_for_a_body_waits_for_it_to_move() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot) = (w.ground, 7);
    let [a, b] = w.bodies;
    let reason = Stated {
        refusal: refusal(
            WAY_BLOCKED,
            format!("{} needs room to pass {}", show(a), show(b)),
        ),
        tested: Some(Tested::Body(b)),
    };
    let stood = Vec3::new(9_000_000, 0, 3_000_000);
    let said = w.asm.skip(
        &w.tree,
        (plan, slot),
        reason.clone(),
        [a].into(),
        Some(stood),
        0,
    );
    assert!(
        said.detail.starts_with(&format!(
            "place {slot} is passed over until {} has moved",
            show(b)
        )),
        "{said:?}"
    );
    assert!(said.detail.ends_with(&reason.refusal.detail), "{said:?}");
    assert_eq!(w.asm.skipped_fact(plan, &said), Some(Tested::Body(b)));
    assert!(
        w.asm.skipped.values().any(|s| s.stood == Some((b, stood))),
        "where the body stood is kept"
    );
    // Where it stood, or a step off it: not tried again. Gone, or 100 mm off: tried again.
    let near = Vec3::new(stood.x + 99_000, 0, stood.z);
    for at in [stood, near] {
        w.asm.retry_skipped(
            &w.tree,
            plan,
            &[a].into(),
            &|id| (id == b).then_some(at),
            TRIED_AGAIN_AFTER - 1,
        );
        assert!(
            w.asm.skipped(plan, slot).is_some(),
            "it has not moved: {at:?}"
        );
    }
    w.asm
        .retry_skipped(&w.tree, plan, &[a].into(), &|_| None, 0);
    assert!(w.asm.skipped(plan, slot).is_none(), "it is gone");
    // #9185: it stands on where it stood, asleep: tried again a minute on all the same.
    w.asm.skip(
        &w.tree,
        (plan, slot),
        reason.clone(),
        [a].into(),
        Some(stood),
        0,
    );
    let stays = |id| (id == b).then_some(stood);
    w.asm
        .retry_skipped(&w.tree, plan, &[a].into(), &stays, TRIED_AGAIN_AFTER);
    assert!(w.asm.skipped(plan, slot).is_none(), "a minute has passed");
    w.asm.skip(
        &w.tree,
        (plan, slot),
        reason.clone(),
        [a].into(),
        Some(stood),
        0,
    );
    let off = Vec3::new(stood.x, 0, stood.z + MOVED_OFF);
    w.asm.retry_skipped(
        &w.tree,
        plan,
        &[a].into(),
        &|id| (id == b).then_some(off),
        0,
    );
    assert!(w.asm.skipped(plan, slot).is_none(), "it has walked off");
}

/// #6034: a place its crew had no way to with its part is tried again once another place of its plan is filled, and
/// not for the time that has passed.
#[test]
fn a_place_with_no_way_to_it_waits_for_another_to_be_filled() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot) = (w.ground, 7);
    let a = w.bodies[0];
    let reason = Stated {
        refusal: refusal("carry-load-blocked", "no way"),
        tested: Some(Tested::AtRest {
            thing: None,
            loose: false,
        }),
    };
    let joins = std::collections::BTreeSet::from([a]);
    let about = About::new(&w.tree, w.crew, [], Vec::new(), 0);
    let place = (plan, slot);
    let again = reason.clone();
    let said = (w.asm).skip_no_way(&w.tree, place, reason, joins.clone(), None, about);
    let until = "passed over until something about its way has moved, another place is filled or emptied, or a member joins: no way";
    assert!(said.detail.ends_with(until), "{said:?}");
    w.asm
        .retry_skipped(&w.tree, plan, &joins, &|_| None, 60 * TRIED_AGAIN_AFTER);
    assert!(w.asm.skipped(plan, slot).is_some());
    // #9142: it is open to another part than the one there was no way with, until that one had none either
    let (tried, other) = (w.crew, w.holders[0]);
    assert!(w.asm.skipped_with(plan, slot, tried).is_some());
    assert!(w.asm.skipped_with(plan, slot, other).is_none());
    let about = About::new(&w.tree, other, [], Vec::new(), 0);
    (w.asm).skip_no_way(&w.tree, place, again, joins.clone(), None, about);
    assert!(w.asm.skipped_with(plan, slot, tried).is_some());
    assert!(w.asm.skipped_with(plan, slot, other).is_some());
    let was = w.asm.skipped.get_mut(&(plan, slot)).unwrap();
    was.filled = was.filled.map(|n| n + 1);
    w.asm.retry_skipped(&w.tree, plan, &joins, &|_| None, 0);
    assert!(w.asm.skipped(plan, slot).is_none());
}

/// #6034: a place its crew had no way to is tried again once a thing that lay about its way, and that no reason
/// names (a crate that shut the way round), is carried off, or a body that stood there holding something has gone, at
/// the soonest a few seconds on. The part that crew itself put down is no such thing.
#[test]
fn a_place_with_no_way_to_it_is_tried_again_once_what_shut_the_way_round_has_moved() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    let (mut w, moved) = (world(8_000_000), world(8_100_000));
    let (plan, slot, crate_, crew) = (w.ground, 7, w.holders[0], w.crew);
    let [a, b] = w.bodies;
    let joins = std::collections::BTreeSet::from([a]);
    let stood = Vec3::new(4_000_000, 0, 0);
    let reason = Stated {
        refusal: refusal("carry-load-blocked", "a seated beam"),
        tested: Some(Tested::AtRest {
            thing: Some(w.crew),
            loose: false,
        }),
    };
    let pass = |w: &mut PutWorld, part, bodies| {
        let about = About::new(&w.tree, part, [crate_], bodies, 0);
        let place = (plan, slot);
        let (reason, joins) = (reason.clone(), joins.clone());
        (w.asm).skip_no_way(&w.tree, place, reason, joins, None, about);
    };
    let still = |_: Id| Some(stood);
    let gone = |_: Id| Some(Vec3::new(5_000_000, 0, 0));
    let soon = TRIED_AFTER_A_MOVE;
    pass(&mut w, crew, vec![(b, stood)]);
    w.asm
        .retry_skipped(&w.tree, plan, &joins, &still, 100 * soon);
    assert!(w.asm.skipped(plan, slot).is_some(), "nothing has moved");
    w.asm
        .retry_skipped(&moved.tree, plan, &joins, &still, soon - 1);
    assert!(w.asm.skipped(plan, slot).is_some(), "not at once");
    w.asm.retry_skipped(&moved.tree, plan, &joins, &still, soon);
    assert!(w.asm.skipped(plan, slot).is_none(), "the crate is gone");
    pass(&mut w, crew, vec![(b, stood)]);
    w.asm.retry_skipped(&w.tree, plan, &joins, &gone, soon);
    assert!(w.asm.skipped(plan, slot).is_none(), "the holder is gone");
    pass(&mut w, crate_, Vec::new());
    w.asm
        .retry_skipped(&moved.tree, plan, &joins, &still, 100 * soon);
    assert!(w.asm.skipped(plan, slot).is_some(), "its own part");
}

/// #9142: there is no way to a place with one part, and what is named is the like one beside it. That a crew of the
/// build lifts that one does not open the place again, or the two would be lifted in turn for ever. Each is tried
/// once. Another's move of it does open the place, and where the crew has laid it elsewhere a minute does.
#[test]
fn i9142_a_place_is_not_opened_by_its_own_crew_lifting_the_part_named() {
    let world = |x| {
        let at = Vec3::new(x, 0, 3_000_000);
        PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor)
    };
    let (mut w, moved) = (world(8_000_000), world(8_100_000));
    let (plan, slot, first, like) = (w.ground, 7, w.crew, w.holders[0]);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    let (soon, minute) = (TRIED_AFTER_A_MOVE, TRIED_AGAIN_AFTER);
    let pass = |asm: &mut Assembly, tree: &Tree, part, named| {
        let reason = Stated {
            refusal: refusal("carry-load-blocked", "no way"),
            tested: Some(Tested::AtRest {
                thing: Some(named),
                loose: true,
            }),
        };
        let about = About::new(tree, part, [first, like], Vec::new(), 0);
        asm.skip_no_way(tree, (plan, slot), reason, joins.clone(), None, about);
    };
    let open = |asm: &mut Assembly, now| {
        asm.retry_skipped(&moved.tree, plan, &joins, &|_| None, now);
        asm.skipped(plan, slot).is_none()
    };
    pass(&mut w.asm, &w.tree, first, like);
    assert!(open(&mut w.asm, soon), "somebody else has moved it");
    pass(&mut w.asm, &w.tree, first, like);
    w.asm.lifted(plan, like);
    assert!(!open(&mut w.asm, soon), "its own crew has");
    assert!(w.asm.skipped_with(plan, slot, first).is_some());
    assert!(w.asm.skipped_with(plan, slot, like).is_none());
    w.asm.taken_up(plan, slot, like, 0);
    assert!(w.asm.skipped(plan, slot).is_some(), "the first stays tried");
    assert!(!open(&mut w.asm, soon + minute - 1));
    assert!(open(&mut w.asm, soon + minute), "it lies elsewhere");
    pass(&mut w.asm, &w.tree, first, like);
    w.asm.lifted(plan, like);
    pass(&mut w.asm, &moved.tree, like, first);
    assert!(!open(&mut w.asm, 100 * minute), "neither has a way");
    assert!(!w.asm.stepped(plan, slot), "nor with no other place open");
    for part in [first, like] {
        assert!(w.asm.skipped_with(plan, slot, part).is_some());
    }
    // Taken from the world as its own crew was about to lift it, it lies nowhere: the place is open.
    let named = w.asm.skipped.get_mut(&(plan, slot)).unwrap();
    assert!(named.thing.is_some_and(|t| t.1.is_some()));
    named.lifted = true;
    let away = Id::new(replica::ids::Scope([0x57; 16]), 1).unwrap();
    named.thing = named.thing.map(|t| (away, t.1));
    assert!(open(&mut w.asm, soon), "it is gone");
}

/// #9142: a place other places wait for is tried again a minute on, whatever its reason was tested against, and says
/// so. While its crew is on its way with a part not tried yet, the parts tried before are kept.
#[test]
fn i9142_a_place_others_wait_for_is_tried_again_a_minute_on() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot, first, like) = (w.ground, 7, w.crew, w.holders[0]);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    let minute = TRIED_AGAIN_AFTER;
    for awaited in [false, true] {
        let mut pass = |part, now| {
            let reason = Stated {
                refusal: refusal("carry-load-blocked", "no way"),
                tested: Some(Tested::AtRest {
                    thing: None,
                    loose: false,
                }),
            };
            let about = About::new(&w.tree, part, [], Vec::new(), now).before(awaited);
            (w.asm).skip_no_way(&w.tree, (plan, slot), reason, joins.clone(), None, about)
        };
        let said = pass(first, 0).detail;
        assert_eq!(
            said.contains("until a minute has passed, something"),
            awaited
        );
        assert_eq!(said.contains("other places wait for it"), awaited);
        let open = |asm: &mut Assembly, now| {
            asm.retry_skipped(&w.tree, plan, &joins, &|_| None, now);
            asm.skipped(plan, slot).is_none()
        };
        assert!(!open(&mut w.asm, minute - 1));
        w.asm.taken_up(plan, slot, like, minute - 1);
        assert!(!open(&mut w.asm, 2 * minute - 2), "its crew has the other");
        assert!(w.asm.skipped_with(plan, slot, first).is_some());
        assert_eq!(open(&mut w.asm, 2 * minute - 1), awaited);
    }
}

/// #9142: with nothing changed, a place others wait for is tried again after 1, 2, 4, 8, 16 and then 30 minutes, and
/// its reason says so. A member who joins opens it at once, and the next wait is a minute again.
#[test]
fn i9142_a_place_barred_for_long_is_tried_again_less_and_less_often() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot, part) = (w.ground, 7, w.crew);
    let [a, b] = w.bodies;
    let [one, two] = [vec![a], vec![a, b]].map(std::collections::BTreeSet::from_iter);
    let mut now = 0;
    let mut waits = |joins: &std::collections::BTreeSet<Id>, rounds: &[i64]| {
        for &minutes in rounds {
            let reason = Stated {
                refusal: refusal("carry-load-blocked", "no way"),
                tested: Some(Tested::AtRest {
                    thing: None,
                    loose: false,
                }),
            };
            let about = About::new(&w.tree, part, [], Vec::new(), now).before(true);
            let said =
                (w.asm).skip_no_way(&w.tree, (plan, slot), reason, joins.clone(), None, about);
            let time = match minutes {
                1 => "a minute has passed, ".to_owned(),
                m => format!("{m} minutes have passed, "),
            };
            assert!(said.detail.contains(&time), "{}", said.detail);
            now += minutes * TRIED_AGAIN_AFTER;
            for (at, open) in [(now - 1, false), (now, true)] {
                (w.asm).retry_skipped(&w.tree, plan, joins, &|_| None, at);
                assert_eq!(w.asm.skipped(plan, slot).is_none(), open, "{minutes}");
            }
        }
    };
    waits(&one, &[1, 2, 4, 8, 16, 30, 30]);
    // Passed over once more, then another joins.
    let about = About::new(&w.tree, part, [], Vec::new(), now).before(true);
    let reason = Stated {
        refusal: refusal("carry-load-blocked", "no way"),
        tested: None,
    };
    (w.asm).skip_no_way(&w.tree, (plan, slot), reason.clone(), one, None, about);
    (w.asm).retry_skipped(&w.tree, plan, &two, &|_| None, now + 1);
    assert!(w.asm.skipped(plan, slot).is_none(), "somebody joined");
    let about = About::new(&w.tree, part, [], Vec::new(), now).before(true);
    let said = (w.asm).skip_no_way(&w.tree, (plan, slot), reason, two, None, about);
    assert!(said.detail.contains("a minute has passed, "), "{said:?}");
}

/// #9142: there is no way to a place for a member of the build who stands there holding something. That this one steps
/// aside opens the place a minute on, and at once where they have left the build.
#[test]
fn i9142_a_place_is_not_opened_at_once_by_a_member_named_who_steps_aside() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot, part) = (w.ground, 7, w.crew);
    let [a, b] = w.bodies;
    let [all, left] = [vec![a, b], vec![a]].map(std::collections::BTreeSet::from_iter);
    let stood = Vec3::new(4_000_000, 0, 0);
    let gone = |_: Id| Some(Vec3::new(4_390_000, 0, 0));
    let (soon, minute) = (TRIED_AFTER_A_MOVE, TRIED_AGAIN_AFTER);
    let later = [
        (soon, false),
        (soon + minute - 1, false),
        (soon + minute, true),
    ];
    for (named, joins, looks) in [
        (true, &all, &later[..]),
        (false, &all, &later[..]),
        (true, &left, &[(soon, true)][..]),
        (false, &left, &[(soon, true)][..]),
    ] {
        let tested = if named {
            Tested::Body(b)
        } else {
            Tested::AtRest {
                thing: None,
                loose: false,
            }
        };
        let reason = Stated {
            refusal: refusal("carry-load-blocked", "no way"),
            tested: Some(tested),
        };
        let about = About::new(&w.tree, part, [], vec![(b, stood)], 0);
        let about = about.of([a, b].map(|id| (id, id)).into());
        let at = named.then_some(stood);
        (w.asm).skip_no_way(&w.tree, (plan, slot), reason, all.clone(), at, about);
        for &(now, open) in looks {
            w.asm.retry_skipped(&w.tree, plan, joins, &gone, now);
            let is = w.asm.skipped(plan, slot).is_none();
            assert_eq!(is, open, "{named} {now} {joins:?}");
            // With no other place open it is taken up at once, while they stand elsewhere.
            assert_eq!(w.asm.stepped(plan, slot), !open);
        }
    }
}

/// #9142: with no other place open, one that its own crew's move alone speaks for is taken up as soon as the member
/// named stands elsewhere, and is passed over again while they stand there.
#[test]
fn i9142_a_place_a_member_was_named_for_is_taken_up_once_they_stand_elsewhere() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot, part) = (w.ground, 7, w.crew);
    let [a, b] = w.bodies;
    let joins = std::collections::BTreeSet::from([a, b]);
    let stood = Vec3::new(4_000_000, 0, 0);
    let reason = Stated {
        refusal: refusal("carry-load-blocked", "no way"),
        tested: Some(Tested::Body(b)),
    };
    let about = About::new(&w.tree, part, [], vec![(b, stood)], 0);
    let about = about.of([a, b].map(|id| (id, id)).into());
    let all = joins.clone();
    (w.asm).skip_no_way(&w.tree, (plan, slot), reason, all, Some(stood), about);
    for (x, now, off) in [
        (4_000_000, 1, false),
        (4_390_000, 2, true),
        (4_000_000, 3, false),
    ] {
        let there = |_: Id| Some(Vec3::new(x, 0, 0));
        w.asm.retry_skipped(&w.tree, plan, &joins, &there, now);
        assert_eq!(w.asm.stepped(plan, slot), off, "{now}");
    }
    w.asm.taken_up(plan, slot, part, 4);
    assert!(w.asm.skipped(plan, slot).is_some(), "they stand there");
    let off = |_: Id| Some(Vec3::new(4_390_000, 0, 0));
    w.asm.retry_skipped(&w.tree, plan, &joins, &off, 4);
    w.asm.taken_up(plan, slot, part, 4);
    assert!(w.asm.skipped(plan, slot).is_none(), "they do not");
}

/// #6034: a place to feed a part from counts with a free thing in the way, which somebody may carry off; not with a
/// thing that holds parts in its places, though they make it read as loose: a build's own frame.
#[test]
fn a_frame_with_parts_in_it_is_no_free_thing_in_the_way() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let thing = |id, loose| AtRest {
        id,
        loose,
        boxes: Fixed::with_heights(Vec::new(), Vec::new()),
    };
    // The crew holds its frame in its place.
    assert_eq!(
        (filled(&w.tree, w.crew), filled(&w.tree, w.holders[0])),
        (1, 0)
    );
    let of = |things: &[AtRest]| feed_block(&w.tree, w.ground, things, &|_| true);
    let (free, frame) = (|| thing(w.holders[0], true), || thing(w.crew, true));
    let fixed = || thing(w.holders[0], false);
    assert_eq!(of(&[free()]), Some(FeedBlock::Free));
    assert_eq!(of(&[fixed()]), Some(FeedBlock::Fixed));
    assert_eq!(of(&[frame()]), None);
    assert_eq!(of(&[free(), frame()]), None);
    assert_eq!(of(&[free(), fixed()]), None);
    assert_eq!(of(&[]), None);
}

/// #11020: a place that the build's own parts leave no way to is tried again a minute later: nobody moves the build.
#[test]
fn i11020_a_place_the_build_itself_shuts_is_tried_again_a_minute_later() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot) = (w.holders[0], 7);
    let joins = std::collections::BTreeSet::from([w.bodies[0]]);
    let tested = Some(Tested::AtRest {
        thing: Some(plan),
        loose: false,
    });
    let reason = Stated {
        refusal: refusal("part.out-of-reach", "no way in".to_owned()),
        tested,
    };
    let said = w
        .asm
        .skip(&w.tree, (plan, slot), reason, joins.clone(), None, 0);
    assert_eq!(
        said.detail,
        format!(
            "place {slot} is passed over until a minute has passed or a member joins: no way in"
        )
    );
    for (now, over) in [(TRIED_AGAIN_AFTER - 1, true), (TRIED_AGAIN_AFTER, false)] {
        w.asm.retry_skipped(&w.tree, plan, &joins, &|_| None, now);
        assert_eq!(w.asm.skipped(plan, slot).is_some(), over, "{now}");
    }
}

/// #8717: a place passed over for one of the build's own members, whose move is not waited for, names that member
/// and is tried again a minute later, not once the member has moved.
#[test]
fn a_place_passed_over_for_a_member_of_the_build_is_tried_again_a_minute_later() {
    let at = Vec3::new(8_000_000, 0, 3_000_000);
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, [1_000_000, 0], Rests::Floor);
    let (plan, slot) = (w.ground, 7);
    let own = w.bodies[0];
    let reason = Stated {
        refusal: refusal(OCCUPIED, format!("{} would stand where it goes", show(own))),
        tested: Some(Tested::Body(own)),
    };
    let joins = std::collections::BTreeSet::from([own]);
    let from = 5_000_000;
    let said = w
        .asm
        .skip(&w.tree, (plan, slot), reason, joins.clone(), None, from);
    assert!(
        said.detail.starts_with(&format!(
            "place {slot} is passed over until a minute has passed or a member joins: {}",
            show(own)
        )),
        "{said:?}"
    );
    assert_eq!(w.asm.skipped_fact(plan, &said), Some(Tested::Body(own)));
    for (now, over) in [
        (from + TRIED_AGAIN_AFTER - 1, true),
        (from + TRIED_AGAIN_AFTER, false),
    ] {
        w.asm.retry_skipped(&w.tree, plan, &joins, &|_| None, now);
        assert_eq!(w.asm.skipped(plan, slot).is_some(), over, "{now}");
    }
}

/// #8717: the fact belongs to one refusal. Another refusal given to the same crew, by name or by words, states
/// none, and neither does the same refusal given to another crew.
#[test]
fn a_pass_names_no_hidden_body_and_says_no_body_only_when_none_is_in_the_way() {
    use replica::encode::Value;
    let mut mint = Minter::new(replica::ids::Scope([0x58; 16]));
    let mut id = || mint.mint().expect("an id");
    let (walker, body, container, thing) = (id(), id(), id(), id());
    let record = |s: &Stated| sim::activity::wait_record(&s.refusal, s.tested);
    let ids = |s: &Stated| {
        let r = record(s);
        (r.get(&4).cloned(), r.contains_key(&5), r.get(&6).cloned())
    };
    // A body in a closed container: the container is named as a thing, the body nowhere.
    let s = pass_stated(walker, false, None, true, Some((body, Some(container))));
    assert_eq!(
        ids(&s),
        (Some(Value::Uint(0)), false, Some(container.to_value()))
    );
    assert!(s.refusal.detail.contains(&show(container)), "{s:?}");
    assert!(!s.refusal.detail.contains(&show(body)), "{s:?}");
    assert!(!format!("{:?}", record(&s)).contains(&format!("{:?}", body.to_value())));
    // A body in the open is named.
    let s = pass_stated(walker, false, None, true, Some((body, None)));
    assert_eq!(ids(&s), (Some(Value::Uint(1)), true, None));
    // A thing at rest with a body in the way too, hidden or not: the thing, and never "no body" or the body.
    for within in [None, Some(container)] {
        let s = pass_stated(
            walker,
            true,
            Some((thing, true)),
            true,
            Some((body, within)),
        );
        assert_eq!(
            ids(&s),
            (Some(Value::Uint(0)), false, Some(thing.to_value()))
        );
        assert!(!s.refusal.detail.contains("no body"), "{s:?}");
        assert!(!s.refusal.detail.contains(&show(body)), "{s:?}");
    }
    // The bodies could not be read: "no body" is not said.
    let s = pass_stated(walker, true, Some((thing, false)), false, None);
    assert!(!s.refusal.detail.contains("no body"), "{s:?}");
    // Read, and none in the way: it is said.
    let s = pass_stated(walker, true, None, true, None);
    assert!(s.refusal.detail.ends_with(", no body"), "{s:?}");
    assert_eq!(pass_stated(walker, false, None, false, None).tested, None);
}

#[test]
fn a_stated_fact_is_read_only_with_its_own_refusal() {
    let mut kept = BTreeMap::new();
    let mut mint = Minter::new(replica::ids::Scope([0x57; 16]));
    let mut id = || mint.mint().expect("an id");
    let (crew, other, body) = (id(), id(), id());
    let said = Assembly::state(
        &mut kept,
        crew,
        way_blocked(Some(Tested::Body(body)), "a needs room to pass b"),
    );
    let read = Assembly::stated_with;
    assert_eq!(read(&kept, crew, &said), Some(Tested::Body(body)));
    assert_eq!(read(&kept, other, &said), None);
    assert_eq!(
        read(&kept, crew, &refusal(WAY_BLOCKED, "other words")),
        None
    );
    assert_eq!(
        read(
            &kept,
            crew,
            &refusal("part.out-of-reach", said.detail.clone())
        ),
        None
    );
    // A later refusal that states nothing takes the earlier fact away.
    Assembly::state(&mut kept, crew, way_blocked(None, "a needs room to pass"));
    assert_eq!(read(&kept, crew, &said), None);
}

/// #7748: two linens a creator places on one laundry line stand at its first two places, not at its one point, and
/// hang from them (the long side down, the top edge at the place); a third keeps its stated spot.
#[test]
fn things_placed_into_a_slot_of_several_stand_apart_and_hang() {
    use replica::edit::{Edit, Op, Ref, Spot};
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/kinds/fibre/laundry_line.json"
    );
    let line = replica::rules::json::parse(&std::fs::read_to_string(path).expect("an entry"))
        .expect("the entry");
    let rows = replica::kinds::defined::slots_of(&line).expect("the line's slots");
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let tree = Tree::start(id(1), Name::new("souls:zone").expect("a name"));
    let spot = |slot, position| Spot {
        slot,
        position,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let place = |name, parent, at, fields| Op::Place {
        name,
        kind: Name::new("yard:thing").expect("a kind"),
        parent,
        at,
        audience: Audience::Everyone,
        fields,
    };
    let stated = Vec3::new(5_000, 0, 0);
    let none = BTreeMap::new;
    let mut edit = Edit {
        intent: id(2),
        actor: replica::effects::Actor::World,
        planned: 0,
        ops: vec![
            place(
                1,
                Ref::Node(id(1)),
                spot(None, Vec3::ZERO),
                BTreeMap::from([(sim::ground::scene::F_SLOTS, rows)]),
            ),
            place(2, Ref::New(1), spot(Some(1), Vec3::ZERO), none()),
            place(3, Ref::New(1), spot(Some(1), Vec3::ZERO), none()),
            place(4, Ref::New(1), spot(Some(1), stated), none()),
        ],
        claim: None,
    };
    placed_in_slots(&mut edit, &tree).expect("places for all");
    let at = |k: usize| match &edit.ops[k] {
        Op::Place { at, .. } => *at,
        _ => unreachable!(),
    };
    // The line's places are 1794 mm up, its point 1500 mm: what fits it is 400 mm wide and 300 mm deep, so it hangs
    // by its depth, its width turned down, its middle 200 mm below; its depth runs along the line.
    assert_eq!(at(1).position, Vec3::new(-600_000, 94_000, 0));
    assert_eq!(at(2).position, Vec3::new(0, 94_000, 0));
    assert_eq!(at(3).position, stated);
    let turn = at(1).orientation;
    let down = turn.rotate(Vec3::new(200_000, 0, 0)).expect("turned");
    let along = turn.rotate(Vec3::new(0, 0, 150_000)).expect("turned");
    assert!(down.y.abs() > 199_000 && down.z.abs() < 1_000, "{down:?}");
    assert!(
        along.x.abs() > 149_000 && along.y.abs() < 1_000,
        "{along:?}"
    );
    assert_eq!(at(0).position, Vec3::ZERO);
}

/// Of a slot that names more places than are looked at, the first take a thing each and the next thing is refused, with
/// what to do; one that states its own spot in the slot, or goes to another slot, is placed.
#[test]
fn i10498_a_thing_placed_past_the_places_of_a_slot_is_refused() {
    use replica::edit::{Edit, Op, Ref, Spot};
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let tree = Tree::start(id(1), Name::new("souls:zone").expect("a name"));
    let most = sim::ground::scene::SLOT_PLACES_MOST;
    let slot = |n: i64| {
        let places = (0..100).flat_map(|k| [k * 40, 700, 0]);
        let row = [n, 0, 700, 0, 0, 100, 0, 0].into_iter().chain(places);
        replica::encode::Value::Array(row.map(replica::sky::int).collect())
    };
    let rows = replica::encode::Value::Array(vec![slot(1), slot(2)]);
    let place = |name, parent, slot, x, fields| Op::Place {
        name,
        kind: Name::new("yard:thing").expect("a kind"),
        parent,
        at: Spot {
            slot,
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        },
        audience: Audience::Everyone,
        fields,
    };
    let slots = BTreeMap::from([(sim::ground::scene::F_SLOTS, rows)]);
    let placed = |things: &[(u64, i64)]| {
        let mut ops = vec![place(1, Ref::Node(id(1)), None, 0, slots.clone())];
        for (n, (slot, x)) in (2..).zip(things) {
            ops.push(place(n, Ref::New(1), Some(*slot), *x, BTreeMap::new()));
        }
        let mut edit = Edit {
            intent: id(2),
            actor: replica::effects::Actor::World,
            planned: 0,
            ops,
            claim: None,
        };
        placed_in_slots(&mut edit, &tree)
    };
    let mut things = vec![(1, 0); most];
    assert!(placed(&things).is_ok());
    things.extend([(2, 0), (1, 5_000)]);
    assert!(placed(&things).is_ok(), "another slot, and its own spot");
    things.push((1, 0));
    let no = placed(&things).expect_err("one more");
    assert_eq!((no.name, no.op), ("slot-occupied", Some(most + 3)));
    assert!(no.detail.contains("; next: "), "{}", no.detail);
}

/// FOR-FABLE 6: a 2x4 fed west over a beam, its crew in line east of the bay. It is raised, then slid; the carrier
/// behind walks it in; the one by the bay, who cannot follow, lets go once the part rests on the beam, never
/// before. With nothing to rest on, or nobody behind to hold it to the end, or the way blocked, it is refused by
/// name. Where it would be fed from is named on the line of its length, clear of where it goes.
#[test]
fn a_fed_part_is_let_go_only_where_it_is_borne_and_another_holds_it() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let c = |n, x: i64, gx: i64| Carrier {
        hands: None,
        body: id(n),
        feet: Vec3::new(x, 0, 0),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(gx, 0, 0),
    };
    // The node 2.2 m east of its slot at carrying height; the back at its west grip, by the bay.
    let from = (Vec3::new(2_200_000, HEIGHT, 0), Quat::IDENTITY);
    let to = (Vec3::new(0, 1_946_000, 0), Quat::IDENTITY);
    let crew = [c(1, 3_282_000, 732_000), c(2, 1_118_000, -732_000)];
    // Ground east of the bay only; the part rests on the beam once its west end is over it (x = 0.6 m).
    let ground = |_: &(), _: Id, _: Vec3, b: Vec3| b.x > 900_000;
    let clear = |_: &(), _: (Vec3, Quat), _: (Vec3, Quat)| Ok(());
    let borne = |_: &(), (p, _): (Vec3, Quat)| p.x - 914_000 < 600_000 && p.y == 1_946_000;
    let feed = Feed {
        load: None,
        most: 2_829_000,
        half_length: 914_000,
        place: 1_082_000,
        clear: &clear,
        straight: &clear,
        planned: &|_, _, _, _| None,
        meets: &|_, _, _| false,
        bears: &borne,
        walk: &ground,
        radius: &|_| sim::ground::HUMAN_RADIUS,
        apart: &[],
        grips: &[],
        over: &|_, _| None,
        into: &|_, _, _| false,
        reads: &|_| UNREAD,
    };
    let f = fed(&(), &crew, from, to, &feed).expect("fed");
    assert_eq!(f.via, (Vec3::new(2_200_000, 1_946_000, 0), Quat::IDENTITY));
    assert_eq!((f.rise, f.slide), (2_250_000, 5_500_000));
    assert_eq!(f.walks.iter().map(|w| w.body).collect::<Vec<_>>(), [id(1)]);
    assert_eq!(f.walks[0].to, Vec3::new(1_082_000, 0, 0));
    // It lets go where its hold is 0.7 m from its feet: the node 1.15 m out, the part's end long over the beam.
    let [(who, when)] = f.lets[..] else {
        panic!("one lets go: {:?}", f.lets)
    };
    assert_eq!(who, id(2));
    let there = between(f.via, to, (0, f.slide), when).unwrap().0;
    assert!((1_100_000..1_160_000).contains(&there.x), "{there:?}");
    // E102 (found on #5386): from where it lets go it steps 0.6 m off the part's line, there before the one walked
    // in beside the part comes within 0.6 m of where it stood: the two never end in one place.
    let [(step, set_off)] = f.asides[..] else {
        panic!("one steps aside: {:?}", f.asides)
    };
    assert_eq!((step.body, set_off), (id(2), when));
    assert_eq!(step.from, crew[1].feet);
    assert_eq!((step.to.x, step.to.z.abs()), (crew[1].feet.x, STEP_ASIDE));
    let there_by = set_off + (STEP_ASIDE * 1_000_000 + step.speed - 1) / step.speed;
    let walker = f.walks[0];
    let gap = |at: Micros| {
        let p = walked_to(&walker, f.slide, at);
        (i128::from(p.x - step.from.x).pow(2) + i128::from(p.z - step.from.z).pow(2)).isqrt()
    };
    assert!(
        gap(there_by) >= i128::from(STEP_ASIDE),
        "stepped off before the walker is near: {} mm at {there_by} µs",
        gap(there_by) / 1000
    );
    // Each end of the slide, the two stand more than a body's width apart.
    let width = 2 * replica::kinds::sizes::Size::Standard.radius_mm() * 1000;
    let end = walked_to(&walker, f.slide, f.slide);
    let apart =
        (i128::from(end.x - step.to.x).pow(2) + i128::from(end.z - step.to.z).pow(2)).isqrt();
    assert!(
        apart > i128::from(width),
        "{} mm apart at the end",
        apart / 1000
    );
    // #8145: for bodies whose heads are higher than the part goes in, the walker stops at the first of its steps
    // clear of it, its hold in reach all the way. Where it could not hold on from there, the feed is refused by name.
    let under = |room: i64| {
        move |_: Id, p: Vec3| {
            let below = p.x.abs() < 914_000 + room && p.z.abs() < 300_000;
            below.then_some(Unfit::Low)
        }
    };
    let short = fed_stating(&(), &crew, from, to, &feed, &under(290_000), &mut None);
    let short = short.expect("fed to a taller crew");
    assert_eq!(short.walks.len(), 1);
    assert_eq!(short.walks[0].to, Vec3::new(1_232_000, 0, 0));
    assert_eq!((short.lets.len(), short.asides.len()), (1, 1));
    let r = fed_stating(&(), &crew, from, to, &feed, &under(900_000), &mut None);
    assert_eq!(r.expect_err("under it, or out of reach").name, OCCUPIED);
    // With no ground either side of the line where it lets go, it is refused by name before anyone moves.
    let pinned = Feed {
        walk: &|_, _, _, b| b.x > 900_000 && b.z == 0,
        ..Feed { ..feed }
    };
    let r = fed(&(), &crew, from, to, &pinned).expect_err("no step aside");
    assert_eq!(r.name, WAY_BLOCKED);
    assert!(r.detail.contains(&show(id(2))), "{}", r.detail);
    // Nothing under it where the carrier by the bay would let go.
    let bare = Feed {
        bears: &|_, _| false,
        ..Feed { ..feed }
    };
    let r = fed(&(), &crew, from, to, &bare).expect_err("unborne");
    assert_eq!(r.name, crate::held_way::UNHELD);
    assert!(r.detail.contains(&show(id(2))), "{}", r.detail);
    // Nobody behind it: both by the bay.
    let nowhere = Feed {
        walk: &|_, _, _, _| false,
        ..Feed { ..feed }
    };
    let r = fed(&(), &crew, from, to, &nowhere).expect_err("unheld");
    assert_eq!(
        r.name,
        crate::held_way::UNHELD,
        "the one behind would let go off the beam"
    );
    // Both would let go where the part rests, and nobody would hold it to its slot.
    let unheld = Feed {
        walk: &|_, _, _, _| false,
        bears: &|_, _| true,
        ..Feed { ..feed }
    };
    assert_eq!(
        fed(&(), &crew, from, to, &unheld).map_err(|r| r.name).err(),
        Some(crate::held_way::UNHELD)
    );
    // The way blocked: the sweep's refusal is the feed's.
    let shut = Feed {
        clear: &|_, _, _| Err(refusal(WAY_BLOCKED, "a post")),
        ..Feed { ..feed }
    };
    assert_eq!(
        fed(&(), &crew, from, to, &shut).map_err(|r| r.name).err(),
        Some(WAY_BLOCKED)
    );
    // Too far to slide, and held across its slot's line.
    let far = (Vec3::new(3_000_000, HEIGHT, 0), Quat::IDENTITY);
    let far_crew = [c(1, 4_082_000, 732_000), c(2, 1_918_000, -732_000)];
    assert_eq!(
        fed(&(), &far_crew, far, to, &feed)
            .map_err(|r| r.name)
            .err(),
        Some("part.out-of-reach")
    );
    let across = (to.0, Quat::from_yaw_mdeg(90_000).unwrap());
    assert_eq!(
        fed(&(), &crew, from, across, &feed)
            .map_err(|r| r.name)
            .err(),
        Some("part.feed-turned")
    );
    // Where from: on the line of its length, its leading carrier 0.2 m clear of its end; with the east side shut,
    // from the west, the crew's front toward the slot.
    assert_eq!(
        fed_from(&(), to, from.0, &feed),
        Some((Vec3::new(2_196_000, HEIGHT, 0), false))
    );
    let west = Feed {
        clear: &|_, a, _| match a.0.x > 0 {
            true => Err(refusal(WAY_BLOCKED, "a stair")),
            false => Ok(()),
        },
        ..Feed { ..feed }
    };
    assert_eq!(
        fed_from(&(), to, from.0, &west),
        Some((Vec3::new(-2_196_000, HEIGHT, 0), true))
    );
    // An unturned load and the same load picked up from its other end both name the east side,
    // keeping the shortest slide when several places that side are clear.
    let reversed = (to.0, Quat::from_yaw_mdeg(180_000).unwrap());
    for (slot, front) in [(to, false), (reversed, true)] {
        assert_eq!(
            fed_from(&(), slot, far.0, &feed),
            Some((Vec3::new(2_196_000, HEIGHT, 0), front))
        );
        assert_eq!(
            fed_from(&(), slot, far.0, &west),
            Some((Vec3::new(-2_196_000, HEIGHT, 0), !front))
        );
    }
    // #9302: the sheet stock stands 4.7 m east. Whichever carrier leads, the short slide
    // from the east is clear. The same order holds when its slot is shifted off the origin.
    let sheet = Feed {
        half_length: 914_500,
        place: 1_254_500,
        ..Feed { ..feed }
    };
    let pile = Vec3::new(69_700_000, HEIGHT, -24_841_000);
    for (turn, front) in [(to.1, false), (reversed.1, true)] {
        let slot = (Vec3::new(65_000_000, 1_991_000, -24_841_000), turn);
        assert_eq!(
            fed_from(&(), slot, pile, &sheet),
            Some((Vec3::new(67_369_000, HEIGHT, -24_841_000), front))
        );
    }
    // A small skew between the feet must not turn the slide into the adjoining sheet.
    let entry = replica::rules::json::parse(include_str!(
        "../../../../../content/kinds/construction/plywood_sheet.json"
    ))
    .unwrap();
    let load = Load::of(&entry).unwrap();
    let at = Vec3::new(65_000_000, 1_991_000, -24_841_000);
    for skew in [300, -179_700] {
        let held = Load {
            turn: Quat::from_yaw_mdeg(-skew).unwrap(),
            ..load
        };
        let crew = Quat::from_yaw_mdeg(skew).unwrap();
        let free = Feed {
            load: Some(&held),
            ..Feed { ..sheet }
        };
        let first = spots_along(pile, (at, crew), &free).next().unwrap();
        assert_ne!(first[1], at.z);
        assert_eq!(
            fed_from(&(), (at, crew), pile, &free).unwrap().0.z,
            first[1]
        );
        // The slot has a close neighbour: a skewed slide clips it, while the
        // part can go in along its length. Both legs still have to clear.
        let exact = Feed {
            clear: &|_, a, _| {
                if a.0.x != at.x && a.0.z != at.z {
                    Err(refusal(WAY_BLOCKED, "the next sheet"))
                } else {
                    Ok(())
                }
            },
            ..free
        };
        assert_eq!(
            fed_from(&(), (at, crew), pile, &exact),
            Some((Vec3::new(67_369_000, HEIGHT, -24_841_000), skew < 0))
        );
        let rotated = Quat::from_yaw_mdeg(skew + 90_000).unwrap();
        let south = Vec3::new(at.x, HEIGHT, at.z + 4_700_000);
        assert_eq!(
            fed_from(&(), (at, rotated), south, &exact).unwrap().0,
            Vec3::new(at.x, HEIGHT, at.z + 2_369_000)
        );
        let upright = Load {
            long: Vec3::new(0, load.half_length, 0),
            ..held
        };
        assert_eq!(feed_axis(crew, Some(&upright)), feed_axis(crew, None));
    }
    // #6034: asked for a crew that is brought there, only where its own feed is admitted with it about the part as it
    // stands about it now.
    let brought = |feed: &Feed<()>| {
        let there = spots_along(from.0, to, feed).find_map(|[x, z]| {
            let p = Vec3::new(x, HEIGHT, z);
            let crew = carriers_at(&crew, from, (p, to.1)).unwrap();
            let will = legs_clear(&(), p, to, feed) && fed(&(), &crew, (p, to.1), to, feed).is_ok();
            will.then_some(p)
        });
        there.map(|p| (p, front_toward(p, to)))
    };
    let (at, front) = brought(&feed).expect("a place to feed it from");
    assert!(at.x > 0 && !front, "{at:?}");
    assert_eq!(brought(&bare), None, "nothing would bear it");
}

/// #9302: a 1.2 m crate lifted onto a stage. Its slot runs north to south. Both the crew's own
/// question and a build's list of places start at the near end, even when the crate is turned around.
#[test]
fn a_crate_is_fed_from_the_nearest_clear_place() {
    let clear = |_: &(), _: (Vec3, Quat), _: (Vec3, Quat)| Ok(());
    let feed = Feed {
        load: None,
        most: 2_200_000,
        half_length: 600_000,
        place: 950_000,
        clear: &clear,
        straight: &clear,
        planned: &|_, _, _, _| None,
        meets: &|_, _, _| false,
        bears: &|_, _| true,
        walk: &|_, _, _, _| true,
        radius: &|_| sim::ground::HUMAN_RADIUS,
        apart: &[],
        grips: &[],
        over: &|_, _| None,
        into: &|_, _, _| false,
        reads: &|_| UNREAD,
    };
    let from = Vec3::new(0, HEIGHT, 3_000_000);
    for yaw in [-90_000, 90_000] {
        let slot = (
            Vec3::new(0, 1_500_000, 0),
            Quat::from_yaw_mdeg(yaw).unwrap(),
        );
        let places: Vec<_> = spots_along(from, slot, &feed).collect();
        assert_eq!(places.len(), 20);
        assert_eq!(places[0], [0, 1_750_000]);
        assert_eq!(places[9], [0, 2_200_000]);
        assert_eq!(places[10], [0, -1_750_000]);
        let center = Vec3::new(0, HEIGHT, 0);
        let mut ties = spots_along(center, slot, &feed);
        assert_eq!(
            ties.next(),
            spot_along(slot, 1, 1_750_000).map(|p| [p.x, p.z])
        );
        let off = Vec3::new(0, HEIGHT, 10_000);
        let mut close = spots_along(off, slot, &feed);
        assert_eq!(close.next(), Some([0, 1_750_000]));
        assert_eq!(close.next(), Some([0, -1_750_000]));
        let first = |feed: &Feed<()>| fed_from(&(), slot, from, feed).map(|(p, _)| p.z);
        assert_eq!(first(&feed), Some(1_750_000));
        let blocked = Feed {
            clear: &|_, a, b| {
                if a.0.z > 0 && b.0.z == 0 {
                    Err(refusal(WAY_BLOCKED, "a rail blocks the slide"))
                } else {
                    Ok(())
                }
            },
            ..Feed { ..feed }
        };
        assert_eq!(first(&blocked), Some(-1_750_000));
    }
}

/// #6034: where no place along a part's length will do, the crew is sent to the nearest one round its slot that will,
/// told which of its ends is toward the slot there.
#[test]
fn a_part_is_fed_from_beside_its_length_where_its_ends_are_shut() {
    let slot = (Vec3::new(0, 1_700_000, 0), Quat::IDENTITY);
    let most = 3_000_000;
    let crew = Vec3::new(2_500_000, 1_000_000, 2_600_000);
    let spots = spots_about(crew, slot.0, most);
    let far = |[x, z]: [i64; 2], b: Vec3| (x - b.x).pow(2) + (z - b.z).pow(2);
    assert!(spots.iter().all(|p| far(*p, slot.0) <= most.pow(2)));
    assert!(spots.is_sorted_by_key(|p| far(*p, crew)), "nearest first");
    let corner = |[x, z]: &[i64; 2]| x.abs() >= 1_500_000 && z.abs() >= 1_500_000;
    let [x, z] = *spots.iter().find(|p| corner(p)).unwrap();
    assert!(x > 0 && z > 0, "the crew's own corner: {x} {z}");
    assert!(!front_toward(Vec3::new(x, crew.y, z), slot), "its back is");
    let [x, z] = *spots.iter().find(|p| corner(p) && p[0] < 0).unwrap();
    assert!(front_toward(Vec3::new(x, crew.y, z), slot));
}

#[test]
fn a_wider_pair_stops_an_installed_step_when_another_body_enters() {
    guard_interrupted_pair(replica::kinds::sizes::Size::Medium, 820_000);
}

#[test]
fn a_fit_awaiting_commit_still_occupies_its_final_pose() {
    use sim::controller::Joint;
    let mut world = PutWorld::new();
    world.put(1_960_000, [980_000, 980_000]).unwrap();
    let key = world.crew;
    let asm = &mut world.asm;
    let s = asm.setting.get_mut(&key).unwrap();
    let end = s.due;
    s.checked = (end, s.end);
    asm.step(&mut world.tree, end);
    // Prepare the seating on a copy. The live tree still has the carried part.
    let mut proposal = world.tree.frozen();
    asm.ready.clear();
    asm.due(&mut proposal, &world.acts, &mut world.mint, end, &|_| {
        sim::ground::HUMAN_RADIUS.into()
    });
    assert!(asm.committing.contains_key(&key));
    assert_eq!(asm.ready.len(), 1);
    let step = asm.ready[0].step;
    assert!(step.seating());
    let mut e = crate::engine::Engine::new(
        asm.seating.header.clone(),
        asm.seating.rules.clone(),
        Vec::new(),
        replica::ids::Scope([0x72; 16]),
    );
    let c = &world.witnesses;
    let before = *c.body(world.stranger).unwrap();
    let toward = |z| {
        let mut after = before;
        after.pose.position.z = z;
        [before, after]
    };
    e.test_fitting(world.asm, key, world.load);
    for at in [end, end + 50_000, end + 30_000_000] {
        let mut joint = e.joint(&world.tree, &Default::default());
        joint.crews(at);
        assert!(joint.passes(c, toward(1_400_000)));
        assert!(
            !joint.passes(c, toward(-1_500_000)),
            "crossing the unwritten part at {at}"
        );
    }
    e.test_fit_written(key, step);
    let mut joint = e.joint(&world.tree, &Default::default());
    assert!(joint.crews(end + 30_050_000).is_empty());
}

#[test]
fn i9397_only_consecutive_refusals_count_on_a_way_back() {
    for explicit in [false, true] {
        let mut w = PutWorld::new();
        w.put(1_960_000, [980_000, 980_000]).unwrap();
        let key = w.crew;
        let asm = &mut w.asm;
        let mut s = asm.setting.remove(&key).unwrap();
        s.explicit = explicit;
        let at = s.due;
        s.checked = (at, s.end);
        asm.stop(&mut w.tree, at, key, s).unwrap();
        let deadline = asm.returning[&key].1;
        let pause = at + 50_000;
        let resumed = pause + STALLED_CLEARABLE;
        let stop = |asm: &mut Assembly, at, why| {
            asm.hold_return(key, refusal(OCCUPIED, why));
            asm.keep_returns(at);
            asm.returning[&key].0.refused_return.as_ref().map(|r| r.0)
        };
        // #9142: so on every way back, not only one its crew asked for: who is in the way is sent clear and told.
        assert_eq!(stop(asm, pause, "first"), Some(pause));
        assert_eq!(stop(asm, resumed - 50_000, "second"), Some(pause));
        let due = deadline + STALLED_CLEARABLE;
        assert_eq!(asm.returning[&key].1, due);
        // Clear at the exact boundary. No timeout or extra shift on a clear step.
        asm.keep_returns(resumed);
        assert!(asm.returning[&key].0.refused_return.is_none());
        assert_eq!(asm.returning[&key].1, due);
        let (s, p, back) = asm.fit_step(key, resumed).unwrap();
        assert!(back);
        assert_ne!(s.checked.1, p);
        s.checked = (resumed, p);
        let next = resumed + 50_000;
        assert_eq!(stop(asm, next, "again"), Some(next));
        assert_eq!(asm.returning[&key].1, due + 50_000);
        assert_eq!(asm.tracks(next)[0].node, p);
    }
}

/// #9142: a board 1.8 m long goes 0.8 m along onto a floor 2 m up, its front walking with it. The back reaches its hold
/// from where it stands, and straight there the board would go through it. Up first and then level it goes over both.
#[test]
fn i9142_a_part_goes_over_a_carrier_who_stands_in_its_straight_way() {
    use sim::activity::carry::clear::{Stands, goes_through};
    let entry = replica::rules::json::parse(
        r#"{"geometry":{"bounds_mm":[1800,40,700]},"crew":{"carry_mm":[[-1250,0,0],[1250,0,0]]},
                "points":{"back":{"role":"grip","at_mm":[-900,9,0]},"front":{"role":"grip","at_mm":[900,9,0]}}}"#,
    );
    let load = Load::of(&entry.unwrap()).unwrap();
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let (front, back) = (id(1), id(2));
    let into = |c: &Carrier, a, b| {
        let holder = Stands {
            body: c.body,
            feet: c.feet,
            radius: 280_000,
            height: 1_750_000,
        };
        goes_through(&load, [a, b], &holder).unwrap()
    };
    let feed = Feed::<()> {
        load: None,
        most: 2_800_000,
        half_length: load.half_length,
        place: 1_250_000,
        clear: &|_, _, _| Ok(()),
        straight: &|_, _, _| Ok(()),
        planned: &|_, _, _, _| None,
        meets: &|_, _, _| false,
        bears: &|_, _| false,
        walk: &|_, _, _, _| true,
        radius: &|_| sim::ground::HUMAN_RADIUS,
        apart: &[],
        grips: &[],
        over: &|_, _| None,
        into: &into,
        reads: &|_| UNREAD,
    };
    let at = |x, y, z| (Vec3::new(x, y, z), Quat::IDENTITY);
    let (from, to) = (at(800_000, HEIGHT, 484_000), at(0, 2_010_000, 0));
    let crew = [(front, 1), (back, -1)].map(|(body, side)| Carrier {
        hands: None,
        body,
        feet: Vec3::new(800_000 + side * 1_250_000, 0, 484_000),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(side * 900_000, 9_000, 0),
    });
    let walks = ways_turning(
        &crew,
        [front, back],
        from.0,
        to.0,
        (from.1, to.1),
        &|_, _, _| true,
    );
    let walkers: Vec<Id> = walks.unwrap().iter().map(|w| w.body).collect();
    assert_eq!(walkers, [front], "the back stands: it reaches its hold");
    let met = |who: &[Id], track: &[_]| super::goes_into(&crew, who, track, &feed);
    assert_eq!(met(&walkers, &[from, to]), Some(back));
    assert_eq!(met(&[front, back], &[from, to]), None, "nobody stands");
    let fed = fed(&(), &crew, from, to, &feed).expect("up first");
    assert_eq!(met(&[], &[from, fed.via, to]), None, "over their heads");
}

/// #6499: a part that goes in lower than its two carriers hold it is slid at the height they carry it at, both
/// walking beside it, and lowered once it is over its place. Where a check of that order says no, there is none, and
/// the feed it was admitted with stands.
#[test]
fn i6499_a_part_that_goes_in_low_is_carried_high_and_lowered_last() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let c = |n, z: i64| Carrier {
        hands: None,
        body: id(n),
        feet: Vec3::new(2_200_000, 0, z),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(0, 0, z.signum() * 732_000),
    };
    let from = (Vec3::new(2_200_000, HEIGHT, 0), Quat::IDENTITY);
    let to = (Vec3::new(0, 551_000, 0), Quat::IDENTITY);
    let crew = [c(1, 1_082_000), c(2, -1_082_000)];
    let clear = |_: &(), _: (Vec3, Quat), _: (Vec3, Quat)| Ok(());
    let feed = Feed {
        load: None,
        most: 2_829_000,
        half_length: 914_000,
        place: 1_082_000,
        clear: &clear,
        straight: &clear,
        planned: &|_, _, _, _| None,
        meets: &|_, _, _| false,
        bears: &|_, _| false,
        walk: &|_, _, _, _| true,
        radius: &|_| sim::ground::HUMAN_RADIUS,
        apart: &[],
        grips: &[],
        over: &|_, _| None,
        into: &|_, _, _| false,
        reads: &|_| UNREAD,
    };
    let low = fed(&(), &crew, from, to, &feed).expect("fed");
    assert_eq!((low.via.0.y, low.lowers), (551_000, false));
    let f = lowered_last(&(), &crew, from, to, &feed, NOBODY_UNDER).expect("the other order");
    assert_eq!(f.via, (Vec3::new(0, HEIGHT, 0), Quat::IDENTITY));
    assert!(f.lowers && f.lets.is_empty() && f.asides.is_empty());
    // The same slide, the same lowering, the same walks: only their order differs.
    assert_eq!((f.rise, f.slide), (low.rise, low.slide));
    assert_eq!(f.walks, low.walks);
    assert_eq!(f.walks.len(), 2);
    // Nobody may walk there, or the lowering meets something, or a carrier could not hold it so high: none.
    let shut = Feed {
        walk: &|_, _, _, _| false,
        ..Feed { ..feed }
    };
    assert!(lowered_last(&(), &crew, from, to, &shut, NOBODY_UNDER).is_err());
    let blocked = |_: &(), a: (Vec3, Quat), b: (Vec3, Quat)| match a.0.y > b.0.y && b.0.x == 0 {
        true => Err(refusal(WAY_BLOCKED, "a rail")),
        false => Ok(()),
    };
    let over = Feed {
        clear: &blocked,
        ..Feed { ..feed }
    };
    let r = lowered_last(&(), &crew, from, to, &over, NOBODY_UNDER);
    let r = r.expect_err("a rail over its place");
    assert_eq!(r.name, WAY_BLOCKED);
    let short = crew.map(|c| Carrier {
        reach: 900_000,
        ..c
    });
    assert!(lowered_last(&(), &short, from, to, &feed, NOBODY_UNDER).is_err());
    // #11574: nor where one of them would end shut in.
    let shut_in = |body: Id, _: Vec3| (body == id(2)).then_some(Unfit::Shut);
    let r = lowered_last(&(), &crew, from, to, &feed, &shut_in);
    assert_eq!(r.expect_err("no way out for the second").name, CUTS_OFF);
}

/// #6499: stopped on its way down, such a part is raised again first, its walkers standing by it, and they set off
/// once, as its slide back starts, with all the slide's time; stopped while it slides, they turn back at once.
#[test]
fn i6499_a_part_stopped_on_its_way_down_is_raised_before_its_walkers_walk_back() {
    for (into, first) in [(9_000_000, true), (5_000_000, false)] {
        let mut world = PutWorld::new();
        world.put(1_960_000, [980_000, 980_000]).unwrap();
        let (key, front) = (world.crew, world.bodies[0]);
        let asm = &mut world.asm;
        let mut s = asm.setting.remove(&key).unwrap();
        let point = |y, x| (Vec3::new(x, y, 0), Quat::IDENTITY);
        s.start = point(HEIGHT, 2_000_000);
        s.end = point(551_000, 0);
        s.t0 = 1_000_000;
        let slid = s.t0 + 8_000_000;
        s.due = slid + 2_000_000;
        s.via = Some((point(HEIGHT, 0), slid));
        s.lowers = true;
        s.walks = vec![Walk {
            body: front,
            from: Vec3::new(3_000_000, 0, 0),
            to: Vec3::new(1_000_000, 0, 0),
            speed: 400_000,
        }];
        let at = s.t0 + into;
        let here = s.on(at);
        assert_eq!(here.0.y < HEIGHT, first, "{here:?}");
        s.checked = (at, here);
        asm.stop(&mut world.tree, at, key, s).unwrap();
        let end = asm.returning[&key].1;
        assert_eq!(end, at + into);
        assert_eq!(asm.raised_first(key), first);
        // How much of the slide there is to walk back.
        assert_eq!(asm.slide_back(key, at), Some(into.min(8_000_000)));
        if !first {
            assert!(asm.slides_back(at).is_empty());
            continue;
        }
        // Its second on the way down is the second it is raised in.
        let up = at + 1_000_000;
        assert!(asm.slides_back(up - 50_000).is_empty());
        assert!(asm.tracks(up - 50_000)[0].node.0.y < HEIGHT);
        assert_eq!(asm.tracks(up)[0].node, point(HEIGHT, 0));
        let back = asm.slides_back(up);
        assert_eq!(back.len(), 1);
        assert_eq!((back[0].0, back[0].2[0].body), (key, front));
        assert_eq!(asm.slide_back(key, up), Some(8_000_000));
        assert!(asm.slides_back(up + 50_000).is_empty());
        assert!(!asm.raised_first(key));
    }
}

#[test]
fn i9398_only_a_partial_straight_fit_paces_each_walk_from_its_actual_start() {
    for (explicit, partial) in [(true, true), (true, false), (false, true)] {
        let mut world = PutWorld::new();
        world.put(1_960_000, [980_000, 980_000]).unwrap();
        let key = world.crew;
        let asm = &mut world.asm;
        let mut s = asm.setting.remove(&key).unwrap();
        s.explicit = explicit;
        s.start = (Vec3::new(0, 500_000, 0), Quat::IDENTITY);
        s.end = (Vec3::new(2_000_000, 500_000, 0), Quat::IDENTITY);
        s.via = None;
        let at = if partial { (s.t0 + s.due) / 2 } else { s.due };
        s.checked = (at, s.on(at));
        asm.stop(&mut world.tree, at, key, s).unwrap();
        let end = asm.returning[&key].1;
        assert!(asm.straight_back(key, end).is_none());
        if !explicit || !partial {
            assert!(asm.straight_back(key, at).is_none());
            continue;
        }
        let now = at + 50_000;
        let span = asm.straight_back(key, now).unwrap();
        assert_eq!(span, end - now);
        let left = Vec3::new(0, 0, -1_000_000);
        let right = Vec3::new(0, 0, 1_000_000);
        let speed = pace(Vec3::new(700_000, 0, right.z), right, span);
        let elapsed = i128::from(span - WALK_EARLY);
        assert!(elapsed > 0);
        assert!(i128::from(speed - 1) * elapsed < 700_000_000_000);
        assert!(i128::from(speed) * elapsed >= 700_000_000_000);
        assert_eq!(pace(left, left, span), 1);
        assert_eq!(asm.returning[&key].1, end);
    }
}

#[test]
fn fit_room_interrupted_return_stays_put_and_resumes_at_its_original_pace() {
    for fed in [false, true] {
        let mut world = PutWorld::new();
        world.put(1_960_000, [980_000, 980_000]).unwrap();
        let key = world.crew;
        let asm = &mut world.asm;
        let mut s = asm.setting.remove(&key).unwrap();
        let point = |y, z| (Vec3::new(5_000_000, y, z), Quat::IDENTITY);
        s.start = point(500_000, 0);
        s.end = point(1_100_000, 3_000_000);
        s.t0 = 1_000_000;
        s.due = s.t0 + 10_000_000;
        s.via = fed.then(|| (point(1_100_000, 0), s.t0 + 2_000_000));
        // Interruption between two controller samples, before the next proposed
        // movement can be written. Hold from the last admitted pose.
        let admitted = s.t0 + 7_000_000;
        let here = s.on(admitted);
        s.checked = (admitted, here);
        s.blocked = Some(refusal(OCCUPIED, "incoming").into());
        let now = admitted + 50_000;
        asm.stop(&mut world.tree, now, key, s).unwrap();
        assert_eq!(asm.tracks(now)[0].node, here);
        let original = asm.returning[&key].clone();
        let t = now + (original.1 - now) / 3;
        let (s, p, back) = asm.fit_step(key, t).unwrap();
        assert!(back);
        assert!(s.blocked.is_none());
        s.checked = (t, p);
        let next = asm.tracks(t + 50_000)[0].node;
        assert_ne!(p, next);
        for delay in [50_000, 120_000_000, 240_000_000] {
            let at = t + delay;
            asm.returning.get_mut(&key).unwrap().0.blocked = Some(refusal(OCCUPIED, "back").into());
            asm.keep_returns(at);
            assert_eq!(asm.tracks(at)[0].node, p);
            assert!(asm.returned(&mut world.tree, at).is_empty());
        }
        let (s, resumed, _) = asm.fit_step(key, t + 240_050_000).unwrap();
        assert!(s.blocked.is_none());
        assert_eq!(resumed, next);
        assert_eq!(
            asm.returned(&mut world.tree, original.1 + 240_000_000)
                .len(),
            1
        );
    }
}

#[test]
fn a_standard_pair_stops_an_installed_step_when_another_body_enters() {
    guard_interrupted_pair(replica::kinds::sizes::Size::Standard, STEP_ASIDE);
}

fn guard_interrupted_pair(size: replica::kinds::sizes::Size, distance: i64) {
    use crate::engine::{guard_wide_passes, start_wide_return};
    use replica::kinds::sizes::{Build, Size};
    let mut world = PutWorld::new();
    world.put(1_960_000, [980_000, 980_000]).unwrap();
    let [front, back] = world.bodies;
    let (mut town, ground) = crate::testbodies::town().unwrap();
    let cut = town.duplicate();
    town.prepare_classes([Size::Medium]).unwrap();
    let mut c = sim::controller::Controller::new();
    let add = |c: &mut sim::controller::Controller, id, size, p| {
        let build = Build {
            size,
            ..Build::STANDARD
        };
        let at = town.surfaces_for(size).unwrap()[&ground]
            .place_built(
                id,
                Frame {
                    node: ground,
                    slot: None,
                },
                p,
                Quat::IDENTITY,
                build,
            )
            .unwrap();
        let family = replica::bodies::Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![],
        };
        c.add_built(family, at, build).unwrap();
    };
    let p = |x, z: i64| Vec3::new(x, 0, 30_000_000 + z);
    add(&mut c, front, size, p(2_200_000, 0));
    add(&mut c, back, size, p(0, 0));
    let visitor = Id::new(replica::ids::Scope([8; 16]), 91).unwrap();
    add(&mut c, visitor, Size::Standard, p(0, 2_000_000));
    let along = Walk {
        body: front,
        from: p(2_200_000, 0),
        to: p(0, 0),
        speed: 420_000,
    };
    let step = Walk {
        body: back,
        from: p(0, 0),
        to: p(0, distance),
        speed: 600_000,
    };
    // A live setting at its release tick. The visitor was clear at admission.
    let s = world.asm.setting.get_mut(&world.crew).unwrap();
    s.ground = ground;
    s.walks = vec![along];
    s.asides = vec![Aside {
        walk: step,
        at: 1_000_000,
        there: 2_400_000,
        out: false,
        back: false,
    }];
    guard_wide_passes(&mut world.asm, &mut c, &world.tree, &town, false, 1_000_000);
    assert!(world.asm.refused.is_empty());
    let due = world.asm.asides(1_000_000);
    assert_eq!(due, [(world.crew, ground, step, false)]);
    c.carry_on(
        back,
        sim::controller::Track {
            link: None,
            line: vec![step.to],
            speed: step.speed,
            to: ground,
            arrive: None,
            hold: false,
        },
    )
    .unwrap();
    assert!(c.carried(back));
    // Same body reobserved 380 mm from its landing.
    assert!(c.remove(visitor));
    add(&mut c, visitor, Size::Standard, p(0, distance + 380_000));
    guard_wide_passes(&mut world.asm, &mut c, &world.tree, &town, false, 1_000_000);
    assert!(!c.carried(back));
    assert_eq!(c.body(back).unwrap().pose.position, step.from);
    assert_eq!(world.asm.refused.len(), 1);
    assert_eq!(world.asm.refused[0].2.name, WAY_BLOCKED);
    // #8717: the refusal states who came in the way, never the member who would have moved.
    let why = world.asm.refused[0].2.clone();
    let tested = world.asm.tested(world.crew, &why);
    assert_eq!(tested, Some(Tested::Body(visitor)), "{why:?}");
    assert!(why.detail.ends_with(&show(visitor)), "{why:?}");
    assert_eq!(world.asm.stopped.len(), 1);
    assert!(!world.asm.setting.contains_key(&world.crew));

    // Now reverse from the far end of a full slide. The visitor only
    // obstructs the walker. The other worker must stay off that line.
    let (_, mut s) = world.asm.stopped.pop().unwrap();
    let t0 = 10_000_000;
    s.t0 = 0;
    s.due = 6_000_000;
    s.via = Some((s.start, 500_000));
    s.asides[0].there = 5_950_000;
    let here = s.end;
    world
        .asm
        .returning
        .insert(world.crew, (s, t0 + 6_000_000, here, t0));
    for id in [front, back, visitor] {
        assert!(c.remove(id));
    }
    add(&mut c, front, size, along.to);
    add(&mut c, back, size, step.to);
    let crew = world.crew;
    let walk = along.back(5_500_000);
    let asm = &mut world.asm;
    if size == Size::Medium {
        // Without the class surface at reversal there is no installed
        // track to cancel. The first clear tick still needs the walk.
        assert!(start_wide_return(asm, &mut c, &cut, crew, ground, walk, t0));
        guard_wide_passes(asm, &mut c, &world.tree, &cut, true, t0);
        assert!(!c.carried(front));
        guard_wide_passes(asm, &mut c, &world.tree, &town, true, t0);
        assert_eq!(c.track_line(front).unwrap(), [along.from]);
        assert_eq!(asm.returning[&crew].0.walks[0].speed, walk.speed);
        assert!(c.remove(front));
        add(&mut c, front, size, along.to);
    }
    add(&mut c, visitor, Size::Standard, p(1_200_000, 0));
    assert!(start_wide_return(
        asm, &mut c, &town, crew, ground, walk, t0
    ));
    assert!(c.carried(front));
    guard_wide_passes(&mut world.asm, &mut c, &world.tree, &town, true, t0);
    assert!(!c.carried(front) && !c.carried(back));
    // #7794: who stands there, for as long as it does.
    let held_by = |asm: &super::Assembly| asm.paused_pass(crew).map(|p| p.by);
    assert_eq!(held_by(&world.asm), Some(visitor));
    let before = world.asm.tracks(t0)[0].node;
    for t in [t0 + 50_000, t0 + 100_000] {
        world.asm.keep_returns(t);
        assert_eq!(world.asm.tracks(t)[0].node, before);
        assert!(world.asm.asides(t).is_empty());
        guard_wide_passes(&mut world.asm, &mut c, &world.tree, &town, true, t);
        assert!(!c.carried(front) && !c.carried(back));
        assert_eq!(held_by(&world.asm), Some(visitor));
    }
    // #9142: it is stated too, with who stands there, so that the crew and that one can be told.
    let stated = world.asm.returning[&crew].0.refused_return.as_ref();
    assert_eq!(
        stated.map(|(since, why)| (*since, why.tested)),
        Some((t0 + 50_000, Some(Tested::Body(visitor))))
    );
    // A retired carrier cannot keep extending a paused return. Retain
    // the other path and let normal return/leave recovery finish it.
    let paused = world.asm.returning[&world.crew].clone();
    assert!(c.remove(front));
    guard_wide_passes(
        &mut world.asm,
        &mut c,
        &world.tree,
        &town,
        true,
        t0 + 100_000,
    );
    world.asm.keep_returns(t0 + 150_000);
    assert_eq!(world.asm.returning[&world.crew].1, paused.1);
    assert!(world.asm.returning[&world.crew].0.paused.is_none());
    world.asm.returning.insert(world.crew, paused);
    add(&mut c, front, size, along.to);
    assert!(c.remove(visitor));
    guard_wide_passes(
        &mut world.asm,
        &mut c,
        &world.tree,
        &town,
        true,
        t0 + 100_000,
    );
    assert!(c.carried(front));
    assert_eq!(c.track_line(front).unwrap(), [along.from]);
    assert!(!c.carried(back));
    assert_eq!(held_by(&world.asm), None);
    world.asm.keep_returns(t0 + 150_000);
    assert_eq!(world.asm.asides(t0 + 150_000).len(), 1);
}

#[test]
fn a_wider_pair_rechecks_the_remaining_path_after_the_rise() {
    use replica::kinds::sizes::Size;
    let room = Size::Medium.apart_mm(Size::Standard);
    let p = |z| Vec3::new(0, 0, z);
    let end = p(820_000);
    assert!(pass_clear(p(0), end, p(2_000_000), room));
    // A newcomer is clear of both workers at rest but in range of the step.
    assert!(!pass_clear(p(0), end, p(1_200_000), room));
    assert!(!pass_clear(p(180_000), end, p(1_200_000), room));
    assert!(pass_clear(p(180_000), p(0), p(1_200_000), room));
    assert!(!pass_clear(end, p(0), p(-500_000), room));
}

#[test]
fn a_wider_pair_steps_clear_only_with_room_and_time_after_release() {
    use replica::kinds::sizes::Size;
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let carrier = |n, x| Carrier {
        hands: None,
        body: id(n),
        feet: Vec3::new(x, 0, 0),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::ZERO,
    };
    let crew = [carrier(1, 3_200_000), carrier(2, 1_000_000)];
    let slide = 5_500_000;
    let walker = Walk {
        body: id(1),
        from: crew[0].feet,
        to: crew[1].feet,
        speed: pace(crew[0].feet, crew[1].feet, slide),
    };
    for (one, two) in [
        (Size::Medium, Size::Medium),
        (Size::Standard, Size::Large),
        (Size::Small, Size::Large),
        (Size::Large, Size::Small),
    ] {
        let room = one.apart_mm(two) * 1000;
        let radius = |body| {
            if body == id(1) {
                one.radius_mm()
            } else {
                two.radius_mm()
            }
        };
        let check = |width: i64, at| {
            let feed = Feed {
                load: None,
                most: 2_829_000,
                half_length: 914_000,
                place: 1_082_000,
                clear: &|_, _, _| Ok(()),
                straight: &|_, _, _| Ok(()),
                planned: &|_, _, _, _| None,
                meets: &|_, _, _| false,
                bears: &|_, _| true,
                walk: &|_: &(), _, _, p| p.z > 0 && p.z <= width,
                radius: &radius,
                apart: &[],
                grips: &[],
                over: &|_, _| None,
                into: &|_, _, _| false,
                reads: &|_| UNREAD,
            };
            step_asides(
                &(),
                &crew,
                (-2_200_000, 0),
                slide,
                &[walker],
                &[(id(2), at)],
                &feed,
            )
        };
        let at = 1_000_000;
        let steps = check(room + 40_000, at).expect("clear side");
        let [(step, start)] = steps[..] else {
            panic!("one release")
        };
        assert_eq!((step.body, start, step.from), (id(2), at, crew[1].feet));
        assert_eq!(step.to, Vec3::new(1_000_000, 0, room + 40_000));
        assert!(step.speed <= STEP_MOST_PACE);
        assert_eq!(check(room, at).unwrap_err().name, WAY_BLOCKED);
        assert_eq!(
            check(room + 40_000, 3_700_000).unwrap_err().name,
            WAY_BLOCKED
        );
    }
}

/// Review of the step aside (#5386): on the way in a step sets off once, at its let-go; on a way back it is taken
/// back once, toward where it set off, as the way back passes the time it was there; one never taken is never
/// taken back. The side is the one clear of the crew's other lines, and a step that would be faster than a walk is
/// refused.
#[test]
fn a_step_aside_is_taken_once_and_back_once_clear_of_the_crew_at_a_walk() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let walk = Walk {
        body: id(2),
        from: Vec3::new(1_000_000, 0, 0),
        to: Vec3::new(1_000_000, 0, -STEP_ASIDE),
        speed: SET_IN_PACE,
    };
    let aside = |w: Walk| Aside {
        walk: w,
        at: 5_000_000,
        there: 6_500_000,
        out: false,
        back: false,
    };
    let mut a = [
        aside(walk),
        aside(Walk {
            body: id(3),
            ..walk
        }),
    ];
    assert!(
        steps_out(&mut a, 4_980_000).is_empty(),
        "not before its let-go"
    );
    assert_eq!(steps_out(&mut a, 5_000_000).len(), 2, "at its let-go");
    assert!(steps_out(&mut a, 5_020_000).is_empty(), "once");
    // The way back replays the way in: a stop at 7 s replays 7 s, then 6.98 s, ...
    assert!(
        steps_back(&mut a, 6_520_000).is_empty(),
        "not while the way back is past where it stood aside"
    );
    let back = steps_back(&mut a, 6_500_000);
    assert_eq!(back.len(), 2);
    assert_eq!(
        (back[0].from, back[0].to, back[0].speed),
        (walk.to, walk.from, walk.speed)
    );
    assert!(steps_back(&mut a, 6_000_000).is_empty(), "once");
    let mut never = [aside(walk)];
    assert!(
        steps_back(&mut never, 4_000_000).is_empty(),
        "a step never taken is never taken back"
    );
    // The side: walkers on the line and 0.6 m to one side of it: it steps to the other.
    let c = |n, x: i64| Carrier {
        hands: None,
        body: id(n),
        feet: Vec3::new(x, 0, 0),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::ZERO,
    };
    let crew = [c(1, 3_200_000), c(2, 1_000_000), c(4, 3_200_000)];
    let on_line = Walk {
        body: id(1),
        from: Vec3::new(3_200_000, 0, 0),
        to: Vec3::new(1_000_000, 0, 0),
        speed: 0,
    };
    let beside = Walk {
        body: id(4),
        from: Vec3::new(3_200_000, 0, -600_000),
        to: Vec3::new(1_000_000, 0, -600_000),
        speed: 0,
    };
    let open = |_: &(), _: Id, _: Vec3, _: Vec3| true;
    let feed = Feed {
        load: None,
        most: 3_000_000,
        half_length: 900_000,
        place: 1_000_000,
        clear: &|_, _, _| Ok(()),
        straight: &|_, _, _| Ok(()),
        planned: &|_, _, _, _| None,
        meets: &|_, _, _| false,
        bears: &|_, _| true,
        walk: &open,
        radius: &|_| sim::ground::HUMAN_RADIUS,
        apart: &[],
        grips: &[],
        over: &|_, _| None,
        into: &|_, _, _| false,
        reads: &|_| UNREAD,
    };
    let slide = 5_500_000;
    let lets = [(id(2), 1_000_000)];
    let steps = step_asides(
        &(),
        &crew,
        (-2_200_000, 0),
        slide,
        &[on_line, beside],
        &lets,
        &feed,
    )
    .expect("a side clear of both");
    assert_eq!(
        steps[0].0.to,
        Vec3::new(1_000_000, 0, STEP_ASIDE),
        "away from the walker beside it"
    );
    // Its far side's ground shut too: refused by name.
    let south = |_: &(), _: Id, _: Vec3, b: Vec3| b.z <= 0;
    let shut = Feed {
        walk: &south,
        ..Feed { ..feed }
    };
    let r = step_asides(
        &(),
        &crew,
        (-2_200_000, 0),
        slide,
        &[on_line, beside],
        &lets,
        &shut,
    )
    .expect_err("no side clear");
    assert_eq!(r.name, WAY_BLOCKED);
    // Let go only a few ticks before the walker comes near: faster than a walk, refused.
    let late = [(id(2), 3_700_000)];
    let r = step_asides(&(), &crew, (-2_200_000, 0), slide, &[on_line], &late, &feed)
        .expect_err("no time");
    assert_eq!(r.name, WAY_BLOCKED);
    assert!(r.detail.contains("faster than a walk"), "{}", r.detail);
}

/// #5067 item 3: a carrier whose grip a track would take beyond its reach, on the plan or above it, is named.
/// #5528 (six_beam under load): an end that would stand 7 mm out of reach where the set-in ends, with no ground
/// beside the part, steps toward its hold until it is 10 mm inside its reach; with no ground that way either, it is
/// refused by name as before.
#[test]
fn an_end_a_little_out_of_reach_at_the_tracks_end_steps_toward_its_hold() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let c = Carrier {
        hands: None,
        body: id(5),
        feet: Vec3::ZERO,
        more: 0,
        reach: 2_060_000,
        grip: Vec3::ZERO,
    };
    let (from, to) = (Vec3::new(600_000, 0, 0), Vec3::new(707_000, 0, 0));
    let turns = (Quat::IDENTITY, Quat::IDENTITY);
    // Beside the part is x = 107 mm; toward the hold, 17 mm.
    let toward = |_: Id, _: Vec3, b: Vec3| b.x < 100_000;
    let walks = ways_turning(&[c], [id(5), id(6)], from, to, turns, &toward).expect("admitted");
    assert_eq!(
        walks,
        vec![Walk {
            body: id(5),
            from: Vec3::ZERO,
            to: Vec3::new(17_000, 0, 0),
            speed: 0
        }]
    );
    let nowhere = |_: Id, _: Vec3, _: Vec3| false;
    let r = ways_turning(&[c], [id(5), id(6)], from, to, turns, &nowhere).expect_err("refused");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.contains("707 mm"), "{}", r.detail);
}

/// #9142: who is wider reaches as far from its edge as any, so farther from its middle, and no farther than that.
#[test]
fn i9142_a_wide_body_reaches_its_grip_from_farther_off() {
    use replica::kinds::sizes::Size;
    let more = Size::Medium.reach_more_mm() * 1000;
    assert!(more > 0);
    let holds = |more: i64, off: i64, hands: bool| {
        let grip = Vec3::new(off, 0, 0);
        let c = Carrier {
            body: Id::new(replica::ids::Scope([1; 16]), 5).expect("an id"),
            feet: Vec3::ZERO,
            more,
            reach: 2_060_000,
            grip,
            hands: hands.then_some([grip; 2]),
        };
        out_of_reach(&[c], (Vec3::ZERO, Quat::IDENTITY)).is_ok()
    };
    for hands in [false, true] {
        assert!(holds(0, GRIP_REACH, hands));
        assert!(!holds(0, GRIP_REACH + 1, hands));
        assert!(holds(more, GRIP_REACH + more, hands));
        assert!(!holds(more, GRIP_REACH + more + 1, hands));
    }
}

#[test]
fn a_carrier_out_of_reach_of_its_grip_is_named() {
    let body = Id::new(replica::ids::Scope([1; 16]), 5).expect("an id");
    let c = Carrier {
        hands: None,
        body,
        feet: Vec3::ZERO,
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(350_000, 0, 0),
    };
    let node = |x: i64, y: i64| (Vec3::new(x, y, 0), Quat::IDENTITY);
    assert_eq!(out_of_reach(&[c], node(0, HEIGHT)), Ok(()));
    assert_eq!(
        out_of_reach(&[c], node(GRIP_REACH - 350_000, HEIGHT)),
        Ok(())
    );
    for (x, y) in [(GRIP_REACH - 349_999, HEIGHT), (0, 2_060_001)] {
        let r = out_of_reach(&[c], node(x, y)).expect_err("out of reach");
        assert_eq!(r.name, "part.grip-out-of-reach");
        assert!(r.detail.contains(&show(body)), "{}", r.detail);
    }
}

/// #5067: a frame that stands is taken from beside its edges (its own x), each carrier within reach of the edge it
/// holds; from 2.2 m off its faces each is named out of reach, 2.16 m from its hold.
#[test]
fn a_standing_frames_carriers_reach_it_from_beside_its_edges_not_from_its_faces() {
    use replica::rules::json;
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction/rack_upright.json");
    let e = json::parse(&std::fs::read_to_string(p).expect("the entry")).expect("json");
    let (load, grips) = (
        Load::of(&e).expect("a load"),
        grips::grips_of(&e).expect("grips"),
    );
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let stood = |n, x: i64, z: i64| Stood {
        body: id(n),
        feet: Vec3::new(x, 0, z),
        more: 0,
        reach: 2_060_000,
    };
    // The frame stands at the origin, its width along x; the take keeps its turn in the crew's slot.
    let taken = |front: Stood, back: Stood| {
        let turn = yaw_toward([front.feet.x - back.feet.x, front.feet.z - back.feet.z])?;
        let crew = Crew {
            grips: &grips,
            load: &load,
            front,
            back,
            sides: &[],
        };
        let node = (Vec3::new(0, sim::activity::carry::STAND_LIFT, 0), turn);
        out_of_reach(&crew.carriers((Vec3::ZERO, conj(turn)?))?, node)
    };
    assert_eq!(
        taken(stood(1, 1_100_000, 0), stood(2, -1_100_000, 0)),
        Ok(())
    );
    let r = taken(stood(1, 0, 2_200_000), stood(2, 0, -2_200_000)).expect_err("out of reach");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.contains(&show(id(1))), "{}", r.detail);
    assert!(
        r.detail.contains("2162 mm") || r.detail.contains("2161 mm"),
        "{}",
        r.detail
    );
}

/// E202 (#5424): a 12 ft frame lying along x is taken with its front at its place and its back 1 m beyond its own:
/// the back, the one off its place, is named, with its grip and where to stand, though the front's hold is out of
/// its reach too (the crew holds the frame between them); from there the take is admitted.
#[test]
fn e202_the_carrier_off_its_place_is_named_with_where_to_stand() {
    use replica::rules::json;
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction/rack_upright_12ft.json");
    let e = json::parse(&std::fs::read_to_string(p).expect("the entry")).expect("json");
    let (load, grips) = (
        Load::of(&e).expect("a load"),
        grips::grips_of(&e).expect("grips"),
    );
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let stood = |n, x: i64| Stood {
        body: id(n),
        feet: Vec3::new(x, 0, 0),
        more: 0,
        reach: 2_060_000,
    };
    let [back, front] = load.places();
    // Its middle at the origin, lying along +x; the take holds it with its middle at the crew's node, between them.
    let take = |f: i64, b: i64| {
        let crew = Crew {
            grips: &grips,
            load: &load,
            front: stood(1, f),
            back: stood(2, b),
            sides: &[],
        };
        let m = load.turn.rotate(load.middle).expect("its middle");
        let held = (Vec3::new(-m.x, 0, -m.z), load.turn);
        crew.reach(
            held,
            (Vec3::new((f + b) / 2, HEIGHT, 0), Quat::IDENTITY),
            [0, 0],
            Some([1, 0]),
        )
    };
    assert_eq!(take(front, back), Ok(()));
    let r = take(front, back - 1_000_000).expect_err("the back 1 m off");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.starts_with("the back stands "), "{}", r.detail);
    assert!(r.detail.contains("grip_low"), "{}", r.detail);
    assert!(
        r.detail
            .ends_with(&format!("next: stand at ({}, 0) mm", back / 1000)),
        "{}",
        r.detail
    );
}

/// #6152: a take holds its part straight above where it rests when every carrier reaches its grip there, and its
/// reach is judged where it holds it. A crew of two beside a standing frame's edges takes it straight up; the same
/// crew stood 1.4 m to one side of it (each 1.4 m from its grip straight up, their middle within [`GRASP`] of it)
/// has it brought to their middle, as before; a crew 2.5 m either side of it, beyond reach of its grips at their
/// middle too, is refused `part.grip-out-of-reach`, with where to stand.
#[test]
fn a_take_judges_its_carriers_reach_where_it_holds_the_part() {
    let taken = |line, side| {
        let away = Vec3::new(20_000_000, 0, 20_000_000);
        let ground = sim::ground::scene::GROUND;
        PutWorld::taking(ground, away, [line, 0], Rests::Ground, Some(side))
    };
    let beside = taken(1_000_000, 0).expect("beside its edges: admitted");
    assert!(beside.straight, "beside its edges: straight up");
    let aside = taken(1_000_000, 1_400_000).expect("1.4 m to one side: admitted");
    assert!(
        !aside.straight,
        "1.4 m to one side: brought to their middle"
    );
    let r = taken(2_500_000, 0)
        .err()
        .expect("2.5 m either side: refused");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.contains("next: stand at"), "{}", r.detail);
}

/// A carrier walks beside a part on its way in only where it reaches its hold from there. Two 1.4 m bodies (they
/// reach 1.65 m) hold a board at 1.2 m; its place is 1 m east and 2 m up, 0.35 m above their reach. Refused
/// `part.grip-out-of-reach`, and no place nearby is named as one it would be admitted from. On main both were let
/// walk beside it, the set-in was admitted and went back part way, and a refusal elsewhere promised that place.
#[test]
fn one_who_would_walk_beside_a_part_must_reach_its_hold_where_the_way_ends() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let c = |n, z: i64, reach: i64| Carrier {
        hands: None,
        body: id(n),
        feet: Vec3::new(0, 0, z + if z > 0 { 350_000 } else { -350_000 }),
        more: 0,
        reach,
        grip: Vec3::new(0, 0, z),
    };
    let (ends, turn) = ([id(1), id(2)], Quat::IDENTITY);
    let (from, to) = (
        Vec3::new(0, 1_200_000, 0),
        Vec3::new(1_000_000, 2_000_000, 0),
    );
    let open = |_: Id, _: Vec3, _: Vec3| true;
    let short = [c(1, 900_000, 1_648_000), c(2, -900_000, 1_648_000)];
    let r = ways(&short, ends, from, to, turn, &open).expect_err("above their reach");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert_eq!(
        admitted_from(&short, ends, (from, turn), (to, turn), &open),
        None,
        "no place is promised"
    );
    // A set-in that stands the part on its end lifts one end's hold 0.9 m by the tilt alone: judged by the part's
    // own rise, as before, so two of 2.06 m are admitted to a middle at 1.2 m and refused one at 2.1 m.
    let [w, _, s, _] = Quat::from_yaw_mdeg(90_000).expect("a quarter turn").parts();
    let up = Quat::new(w, s, 0, 0).expect("the same about x");
    let two = [c(1, 900_000, 2_060_000), c(2, -900_000, 2_060_000)];
    let stood = |y| {
        let to = Vec3::new(1_000_000, y, 0);
        ways_turning(&two, ends, from, to, (turn, up), &open).map(|w| w.len())
    };
    assert_eq!(stood(1_200_000), Ok(2));
    assert_eq!(
        stood(2_100_000).map_err(|r| r.name),
        Err("part.grip-out-of-reach")
    );
    // Two who reach 2.06 m walk beside it as before.
    let tall = [c(1, 900_000, 2_060_000), c(2, -900_000, 2_060_000)];
    let w = ways(&tall, ends, from, to, turn, &open).expect("admitted");
    assert_eq!(w.len(), 2, "both walk beside it");
}

/// #5067: on a set-in track that moves the part on the plan, its side carriers walk beside it and its front and its
/// back stand while they reach their holds at both ends; a carrier who can neither stand within reach nor walk is
/// named before anyone moves; a track straight down moves nobody.
#[test]
fn on_a_set_in_track_each_carrier_stands_within_reach_or_walks_beside_the_part() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let c = |n, x: i64, z: i64, gx: i64, gz: i64| Carrier {
        hands: None,
        body: id(n),
        feet: Vec3::new(x, 0, z),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(gx, 0, gz),
    };
    // A beam along z in the crew's slot: its ends 0.35 m beyond their grips, a side either side of it 0.45 m off
    // its middle line, each holding its edge.
    let crew = [
        c(1, 0, 1_447_000, 0, 1_097_000),
        c(2, 0, -1_447_000, 0, -1_097_000),
        c(3, -450_000, -400_000, -25_500, -400_000),
        c(4, 450_000, 400_000, 25_500, 400_000),
    ];
    let (ends, from, turn) = ([id(1), id(2)], Vec3::new(0, HEIGHT, 0), Quat::IDENTITY);
    let open = |_: Id, _: Vec3, _: Vec3| true;
    let walled = |_: Id, _: Vec3, _: Vec3| false;
    let who = |w: &[Walk]| w.iter().map(|w| w.body).collect::<Vec<_>>();
    // Straight down: nobody walks.
    assert_eq!(
        ways(&crew, ends, from, Vec3::ZERO, turn, &open),
        Ok(Vec::new())
    );
    // #7233: set down 18 mm off where it is held, away from its front, who stood 693 mm from its hold: 711 mm where
    // the track ends. Too short a track to walk beside it, the front steps toward its hold, to 10 mm inside its
    // reach; with no ground to step on it is refused by name, as before.
    let short = [c(1, 0, 1_790_000, 0, 1_097_000), crew[1]];
    let down = Vec3::new(0, 0, -18_000);
    let w = ways(&short, ends, from, down, turn, &open).expect("admitted");
    assert_eq!(who(&w), [id(1)]);
    assert_eq!(w[0].to.z - (down.z + 1_097_000), GRIP_REACH - STEP_MARGIN);
    let r = ways(&short, ends, from, down, turn, &walled).expect_err("out of reach");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.contains("would stand 711 mm"), "{}", r.detail);
    // 0.45 m east: the sides walk beside it, the ends stand, 0.57 m from their holds at its end.
    let east = Vec3::new(450_000, 0, 0);
    let w = ways(&crew, ends, from, east, turn, &open).expect("admitted");
    assert_eq!(who(&w), [id(3), id(4)]);
    assert_eq!(
        (w[0].to, w[1].to),
        (Vec3::new(0, 0, -400_000), Vec3::new(900_000, 0, 400_000))
    );
    assert_eq!(pace(w[0].from, w[0].to, 1_000_000), 500_000);
    assert_eq!(w[0].back(1_000_000).to, w[0].from);
    // No ground beside it: the west side would be 0.87 m from its hold where the track ends. Named, nothing moved.
    let r = ways(&crew, ends, from, east, turn, &walled).expect_err("out of reach");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.contains(&show(id(3))), "{}", r.detail);
    // The east side alone stands when it cannot walk: the part comes toward it, within its reach.
    let three = [crew[0], crew[1], crew[3]];
    assert_eq!(
        ways(&three, ends, from, east, turn, &walled),
        Ok(Vec::new())
    );
    // 0.9 m east the ends cannot stand either (0.96 m): the whole crew walks beside it, or is refused by name.
    let far = Vec3::new(900_000, 0, 0);
    let w = ways(&crew, ends, from, far, turn, &open).expect("admitted");
    assert_eq!(who(&w), [id(1), id(2), id(3), id(4)]);
    let r = ways(&crew, ends, from, far, turn, &walled).expect_err("out of reach");
    assert!(r.detail.contains(&show(id(1))), "{}", r.detail);
    // #5067 item 4: refused, the nearest place the crew's node would be admitted from, the same `ways` with the
    // whole crew there: with nobody able to walk on the track, where every carrier stands within reach where the
    // set-in ends. Each carrier must walk from where it stands to that place (#7755), so only that walk is open.
    let arrive = |_: Id, a: Vec3, b: Vec3| {
        crew.iter().any(|c| c.feet == a) && !crew.iter().any(|c| c.feet == b)
    };
    let at = admitted_from(&crew, ends, (from, turn), (far, turn), &arrive).expect("a place");
    assert!(
        ways(
            &crew.map(|c| Carrier {
                feet: Vec3::new(c.feet.x + at.x, 0, c.feet.z + at.z),
                ..c
            }),
            ends,
            at,
            far,
            turn,
            &walled
        )
        .is_ok()
    );
    assert!(
        at.x > 0 && at.x < far.x && at.z == 0 && at.y == from.y,
        "toward where it goes: {at:?}"
    );
    // Nowhere within a metre of where it goes, a crew none of whose carriers reaches its hold at the start.
    let off = [c(1, 0, 3_000_000, 0, 1_097_000), crew[1]];
    assert_eq!(
        admitted_from(&off, ends, (from, turn), (far, turn), &walled),
        None
    );
    // #7181: where the track ends each end's place beside the part is within a body's room of what stands beside
    // the place it goes (ground it cannot walk from 1.30 m to 1.46 m off the part's middle, as by a post): each
    // walks instead to the nearest place beyond it on its line from its hold, 10 mm past the room, in reach.
    let room = |_: Id, _: Vec3, b: Vec3| !(1_300_000..1_460_000).contains(&b.z.abs());
    let w = ways(&crew, ends, from, far, turn, &room).expect("admitted");
    assert_eq!(who(&w), [id(1), id(2), id(3), id(4)]);
    assert_eq!(
        (w[0].to, w[1].to),
        (
            Vec3::new(900_000, 0, 1_467_000),
            Vec3::new(900_000, 0, -1_467_000)
        ),
        "beyond the room, on its line from the hold"
    );
    assert!(
        out_of_reach(
            &[Carrier {
                feet: w[0].to,
                ..crew[0]
            }],
            (far, turn)
        )
        .is_ok()
    );
    // Its place keeps the hold's last 40 mm in hand: 400 mm from its hold where the track ends, ground only from
    // 1.74 m out (a place 650 mm from the hold) it is walked; ground only from 1.75 m (660 mm: within 700 mm of
    // the hold at the track's end, but not while the hold still comes on as it stands) it is not. Its 0.3 m step
    // would allow either: here the reach binds.
    let hold = (far, turn);
    let beside = Vec3::new(900_000, 0, 1_497_000);
    let ground_from = |z: i64| move |p: Vec3| p.z >= z;
    assert_eq!(
        step_beyond(&crew[0], hold, beside, &ground_from(1_740_000)),
        Some(Vec3::new(900_000, 0, 1_747_000))
    );
    assert_eq!(
        step_beyond(&crew[0], hold, beside, &ground_from(1_750_000)),
        None
    );
    // A room deeper than its reach from its hold allows: refused by name, as before.
    let deep = |_: Id, _: Vec3, b: Vec3| !(1_300_000..1_800_000).contains(&b.z.abs());
    let r = ways(&crew, ends, from, far, turn, &deep).expect_err("no place in reach");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(r.detail.contains(&show(id(1))), "{}", r.detail);
    // Out of reach where the track would start: refused whoever could walk.
    let mut off = crew;
    off[1].feet.z -= 400_000;
    let r = ways(&off, ends, from, east, turn, &open).expect_err("out of reach");
    assert!(r.detail.contains(&show(id(2))), "{}", r.detail);
    // #7310: an unseat's ends gripped at their places, 0.35 m beyond the grips, with a post 0.39 m wide of each
    // place's line just inside it (a body's room round it reaching 1.89 m off the part's middle, as the shade's
    // bents' posts do round its cloth): their way across the part's line, out to where its sides stand (1.3 m), is
    // not ground, so each walks out on its own line from its hold to the first place past the posts' room.
    let hold = (Vec3::new(0, HEIGHT, 0), turn);
    let posts = |a: Vec3, b: Vec3| {
        let n = 100;
        (0..=n).all(|k| {
            let (x, z) = (a.x + (b.x - a.x) * k / n, a.z + (b.z - a.z) * k / n);
            [850_000, -850_000].iter().all(|px| {
                [1_500_000, -1_500_000].iter().all(|pz| {
                    let (dx, dz) = (i128::from(x - px), i128::from(z - pz));
                    dx * dx + dz * dz >= 390_000i128.pow(2)
                })
            })
        })
    };
    let across = [1_300_000, 0];
    let cloth = [
        c(1, 0, 1_740_000, 0, 1_390_000),
        c(2, 0, -1_740_000, 0, -1_390_000),
    ];
    let out = cloth
        .iter()
        .map(|e| unseat_place(e, hold, None, across, &posts))
        .collect::<Vec<_>>();
    assert_eq!(
        out,
        [
            Some(Vec3::new(0, 0, 1_890_000)),
            Some(Vec3::new(0, 0, -1_890_000))
        ],
        "past the posts' room, on its line from the hold"
    );
    // On open ground, or a side carrier: it stays.
    let open_ground = |_: Vec3, _: Vec3| true;
    assert_eq!(
        unseat_place(&cloth[0], hold, None, across, &open_ground),
        None
    );
    // A rack's beam seated through its two frames, between each frame's two uprights (0.9 m deep, its line
    // midway), 2.4 m long along x at 1.5 m up: each end's place, 0.35 m beyond its grip, is 0.2 m outside its frame's
    // uprights, clear of their room (0.35 m round each) where it stands, but its way across the beam's line (into
    // the bay's depth and out, 0.9 m each way) passes inside it; so it walks out along the beam's line past it.
    let beam = [
        Carrier {
            hands: None,
            body: id(5),
            feet: Vec3::new(1_450_000, 0, 0),
            more: 0,
            reach: 2_060_000,
            grip: Vec3::new(1_100_000, 0, 0),
        },
        Carrier {
            hands: None,
            body: id(6),
            feet: Vec3::new(-1_450_000, 0, 0),
            more: 0,
            reach: 2_060_000,
            grip: Vec3::new(-1_100_000, 0, 0),
        },
    ];
    let high = (Vec3::new(0, 1_500_000, 0), turn);
    let uprights = |a: Vec3, b: Vec3| {
        let n = 100;
        (0..=n).all(|k| {
            let (x, z) = (a.x + (b.x - a.x) * k / n, a.z + (b.z - a.z) * k / n);
            [1_250_000, -1_250_000].iter().all(|ux| {
                [450_000, -450_000].iter().all(|uz| {
                    let (dx, dz) = (i128::from(x - ux), i128::from(z - uz));
                    dx * dx + dz * dz >= 350_000i128.pow(2)
                })
            })
        })
    };
    let out = beam
        .iter()
        .map(|e| unseat_place(e, high, None, [0, 900_000], &uprights))
        .collect::<Vec<_>>();
    assert_eq!(
        out,
        [
            Some(Vec3::new(1_600_000, 0, 0)),
            Some(Vec3::new(-1_600_000, 0, 0))
        ],
        "past the uprights' room, along the beam's line"
    );
    for (e, p) in beam.iter().zip(&out) {
        let p = p.expect("a place");
        assert!(out_of_reach(&[Carrier { feet: p, ..*e }], high).is_ok());
    }
    // Its east end walked there 150 mm off the beam's line (a walk ends within some centimetres): it goes to its own
    // place on the beam's line first ([`end_place`]: its hold, 1.1 m east of the middle, out by the load's reach),
    // then past the uprights' room as before, so the crew holds the beam along its own line.
    let place = end_place(
        Vec3::new(1_100_000, 1_500_000, 0),
        Vec3::new(0, 1_500_000, 0),
        [1_200_000, 0],
        [350_000, 350_000],
        Vec3::ZERO,
    );
    assert_eq!(place, Some(Vec3::new(1_450_000, 0, 0)));
    let crooked = Carrier {
        feet: Vec3::new(1_440_000, 0, 150_000),
        ..beam[0]
    };
    assert_eq!(
        unseat_place(&crooked, high, place, [0, 900_000], &uprights),
        Some(Vec3::new(1_600_000, 0, 0)),
        "onto its line, then past the uprights"
    );
    // On open ground it only squares up; standing at its place there it stays.
    assert_eq!(
        unseat_place(&crooked, high, place, [0, 900_000], &open_ground),
        place
    );
    assert_eq!(
        unseat_place(&beam[0], high, place, [0, 900_000], &open_ground),
        None
    );
    // As a rack bay seats its beam (`rack_bay`): along z between two frames 2.9 m apart, its line 28 mm inside its
    // frame's posts' line (posts at x 28 mm and -1.172 m, z ±1.448 m, a body's room 0.35 m round each). Its end's place
    // (0.35 m beyond its grip, `rack_beam`'s at 1.197 m) is inside a post's room, so a walk to it ends beyond, here 60 mm off the
    // beam's line: it squares onto the line where it stands, and from there its way across is clear, so it goes no
    // farther. The step beyond is not needed on a rack; the squaring is.
    let posts = |a: Vec3, b: Vec3| {
        let n = 100;
        (0..=n).all(|k| {
            let (x, z) = (a.x + (b.x - a.x) * k / n, a.z + (b.z - a.z) * k / n);
            [
                (28_000, 1_448_000),
                (-1_172_000, 1_448_000),
                (28_000, -1_448_000),
                (-1_172_000, -1_448_000),
            ]
            .iter()
            .all(|(px, pz)| {
                let (dx, dz) = (i128::from(x - px), i128::from(z - pz));
                dx * dx + dz * dz >= 350_000i128.pow(2)
            })
        })
    };
    let rack_end = Carrier {
        hands: None,
        body: id(7),
        feet: Vec3::new(60_000, 0, 1_800_000),
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(0, 0, 1_197_000),
    };
    let seated = (Vec3::new(0, 863_000, 0), turn);
    let place = end_place(
        Vec3::new(0, 0, 1_197_000),
        Vec3::ZERO,
        [0, 1_450_000],
        [350_000, 350_000],
        rack_end.feet,
    );
    assert_eq!(
        place,
        Some(Vec3::new(0, 0, 1_800_000)),
        "on its line where it stands"
    );
    assert_eq!(
        unseat_place(&rack_end, seated, place, [500_000, 0], &posts),
        place,
        "squared, and no farther"
    );
    // A squaring walk is a few centimetres: one more than a step in (0.3 m) is not taken.
    let far = Carrier {
        feet: Vec3::new(400_000, 0, 1_800_000),
        ..rack_end
    };
    assert_eq!(
        unseat_place(&far, seated, place, [500_000, 0], &open_ground),
        None
    );
    // An unseat the world takes from where its ends stand is never refused for where they would go: when the take is
    // not admitted from there, they stay with no walk; when it is, they walk.
    let walk = Walk {
        body: id(1),
        from: Vec3::new(0, 0, 1_740_000),
        to: Vec3::new(0, 0, 1_890_000),
        speed: SET_IN_PACE,
    };
    let old = [(id(1), walk.from), (id(2), Vec3::new(0, 0, -1_740_000))];
    assert_eq!(
        unseat_ends(old, vec![walk], false, &mut |_| false),
        ([old[0].1, old[1].1], Vec::new())
    );
    assert_eq!(
        unseat_ends(old, vec![walk], false, &mut |_| true),
        ([walk.to, old[1].1], vec![walk])
    );
    // An end already carried on a track (mid-walk): no walk, the take from where they stand, its check not asked.
    assert_eq!(
        unseat_ends(old, vec![walk], true, &mut |_| unreachable!("not asked")),
        ([old[0].1, old[1].1], Vec::new())
    );
    // An axis pointing west: the west end is on its plus side, out by the front's reach.
    assert_eq!(
        end_place(
            Vec3::new(-1_100_000, 0, 20_000),
            Vec3::ZERO,
            [-2_400_000, 0],
            [300_000, 350_000],
            Vec3::ZERO
        ),
        Some(Vec3::new(-1_450_000, 0, 0))
    );
}

/// A part handed up is seated by those above who hold it to the end, and no higher once they have let go.
#[test]
fn a_part_is_seated_as_high_as_those_who_hold_it_there_reach() {
    let reach = sim::slots::standing_reach(sim::slots::STANDARD_BUILD);
    // A deck 2,010 mm over the crew's feet, a place 3,942 mm over them.
    let id = Id::new(replica::ids::Scope([1; 16]), 1).expect("an id");
    let up = (id, 2_010_000 + reach);
    let place = 3_942_000;
    assert!(within_reach(place, reach_of(reach, &[up])).is_ok());
    // Nobody above holds it, or the one who did has left: the crew's own reach, as before.
    let r = within_reach(place, reach_of(reach, &[])).expect_err("refused");
    assert_eq!(r.name, "reach.too-high");
    // One on the crew's own level adds nothing, nor does one who does not stand.
    for low in [reach, i64::MIN] {
        assert_eq!(reach_of(reach, &[(up.0, low)]), reach);
    }
    // Higher than those above reach is refused as well.
    assert!(within_reach(up.1 + 1, reach_of(reach, &[up])).is_err());
    // On its way in: judged at its end by the one above, and once that one has left (#9274) by the crew alone.
    let here = (Vec3::ZERO, Quat::IDENTITY);
    let target = Target {
        to: Frame {
            node: id,
            slot: None,
        },
        place: Vec3::ZERO,
        turn: Quat::IDENTITY,
        at: Vec3::ZERO,
        joins: Vec::new(),
        hold: false,
    };
    let ends = ((here, 0), (here, 1));
    let mut s = Setting {
        taken: vec![(id, Vec3::ZERO, 0, None)],
        above: vec![up],
        ..Setting::new(
            id,
            target,
            (id, id),
            id,
            reach,
            ends.0,
            ends.1,
            0,
            Vec::new(),
        )
    };
    assert!(within_reach(place, s.reach_at_end()).is_ok());
    s.drop_hold(id);
    assert!(s.taken.is_empty());
    assert_eq!(s.reach_at_end(), reach);
}

/// A take of a part above its carriers' standing reach is refused by name (the served test world has none that
/// high: its frames stand on a low stand and its beams lie on the ground).
#[test]
fn a_part_above_standing_reach_is_refused_by_name() {
    let reach = sim::slots::standing_reach(sim::slots::STANDARD_BUILD);
    assert!(within_reach(reach, reach).is_ok());
    let r = within_reach(reach + 1, reach).expect_err("refused");
    assert_eq!(r.name, "reach.too-high");
}

/// A world in memory for [`Assembly::put`] itself (#5612): an open ground and a standing frame a crew of two has
/// taken, with no served world, so every place in it is exact. The frame is the library's, with its own two posts.
struct PutWorld {
    load: Load,
    witnesses: sim::controller::Controller,
    tree: Tree,
    acts: Activities,
    asm: Assembly,
    mint: Minter,
    ground: Id,
    crew: Id,
    bodies: [Id; 2],
    /// A body not of the crew, when there is one, and how it is; whether the boxes let a step through.
    stranger: Id,
    /// What holds it when something does, and what holds that ([`Rests::Within`]).
    holders: [Id; 2],
    lies: bool,
    height_mm: i64,
    open: bool,
    /// How the crew's line is turned from the frame's, and so how the frame is held: the direction of its front on
    /// the plan (µm, 1 m long) and the node's turn.
    line: [i64; 2],
    turn: Quat,
    /// How high the front's and the back's ground is, µm (a slope's).
    rise: [i64; 2],
    /// When the put is asked.
    now: Micros,
    /// Whether its take held the frame straight up where it stood (#6152, [`Taken::held`]).
    straight: bool,
    /// #8844: the point the holder's entry gives its slot 7, for a holder that lists none ([`Rests::SeatOfNoPoint`]).
    given: Option<Vec3>,
}

/// Half the frame's width: where each carrier holds its edge, µm from its middle.
const EDGE: i64 = 609_500;

/// What the body not of the crew is on, and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rests {
    /// The crew's own ground, still.
    Ground,
    /// The same, with a sample at 0 that gives it this speed along x, µm/s.
    Moving(i64),
    /// A holder's own floor, the holder on the crew's ground (a porch, a deck).
    Floor,
    /// A holder's own floor, that holder on the floor of another on the crew's ground.
    Within,
    /// A holder's slot (a seat), and one whose point the holder does not state, so nothing says where it is.
    Slot,
    SeatOfNoPoint,
    /// #8844 review: the same, the holder on its own course and away from where the tree placed it (a balloon
    /// aloft): where its rider is is nowhere near the put.
    Aloft,
}

#[test]
fn restarted_beam_retained_pose_has_an_approach_without_obstacles() {
    use replica::effects::{Body, Change, ChangeRec, Rest};
    use sim::ground::{HUMAN_RADIUS, scene};
    let entry = replica::rules::json::parse(include_str!(
        "../../../../../content/kinds/construction/deck_beam.json"
    ))
    .unwrap();
    let load = Load::of(&entry).unwrap();
    let grips = grips::grips_of(&entry).unwrap();
    let mut w = PutWorld::new();
    let part = w.asm.held[&w.crew];
    let set = ChangeRec {
        change: Change::Set {
            node: part,
            field: scene::F_SOLIDS,
            to: scene::solids_for_entry(&entry).unwrap().unwrap(),
            by: None,
        },
        rest: Rest::new(),
    };
    w.asm
        .seating
        .write(
            &mut w.tree,
            w.now,
            vec![(part, Audience::Everyone, Body::Changes(vec![set]))],
        )
        .unwrap();
    let held = (
        Vec3::ZERO,
        Quat::new(757_678_209, 0, 760_818_793, 0).unwrap(),
    );
    let to = (
        Vec3::new(64_428_000, 500_000, -24_000_000),
        conj(held.1).unwrap(),
    );
    let clear = |at| {
        !scene::cut_at(
            &w.tree,
            w.ground,
            part,
            Frame {
                node: w.ground,
                slot: None,
            },
            to.0,
            Quat::IDENTITY,
            HUMAN_RADIUS,
            at,
        )
        .unwrap()
    };
    assert!(
        !clear(Vec3::new(to.0.x, 0, to.0.z)),
        "the final cut is live"
    );
    let body = |k: usize, x, z| Stood {
        body: w.bodies[k],
        feet: Vec3::new(x, 0, z),
        more: 0,
        reach: 2_060_000,
    };
    for (front, back, from) in [
        (
            body(0, 69_693_413, -23_206_696),
            body(1, 69_700_000, -24_800_000),
            (
                Vec3::new(69_696_706, 1_050_000, -24_003_348),
                Quat::new(757_678_210, 0, -760_818_793, 0).unwrap(),
            ),
        ),
        (
            body(0, 69_203_413, -23_206_325),
            body(1, 69_267_117, -24_799_669),
            (
                Vec3::new(69_235_265, 1_050_000, -24_002_997),
                Quat::new(743_926_663, 0, -774_270_382, 0).unwrap(),
            ),
        ),
    ] {
        let crew = Crew {
            grips: &grips,
            load: &load,
            front,
            back,
            sides: &[],
        };
        let carriers = crew.carriers(held).unwrap();
        assert_eq!(carriers.len(), 2);
        out_of_reach(&carriers, from).expect("retained contacts remain reachable");
        let open = |_, _, _| true;
        admitted_from(&carriers, w.bodies, from, to, &open).expect("open approach");
        let clear = |_, at| clear(at);
        admitted_clear_from(&carriers, w.bodies, from, to, &open, &clear, &|_| true)
            .unwrap_or_else(|| panic!("no approach around the actual seated cut from {from:?}"));
    }
}

impl PutWorld {
    fn new() -> PutWorld {
        PutWorld::with(Vec3::new(20_000_000, 0, 20_000_000))
    }

    /// [`PutWorld::new`] with a body not of the crew standing at `stranger`.
    fn with(stranger_at: Vec3) -> PutWorld {
        PutWorld::made(stranger_at, [1_000_000, 0])
    }

    /// [`PutWorld::with`], the frame taken by a crew whose front stands 1 m from its middle by `line` (µm on the
    /// plan), its back opposite: so the frame is held turned by that much from the crew's line.
    fn made(stranger_at: Vec3, line: [i64; 2]) -> PutWorld {
        PutWorld::on(sim::ground::scene::GROUND, stranger_at, line)
    }

    /// [`PutWorld::made`] on ground of the kind `ground_kind`.
    fn on(ground_kind: &str, stranger_at: Vec3, line: [i64; 2]) -> PutWorld {
        PutWorld::resting(ground_kind, stranger_at, line, Rests::Ground)
    }

    /// [`PutWorld::on`], the body not of the crew at `stranger_at` of the ground as `rests` says.
    fn resting(ground_kind: &str, stranger_at: Vec3, line: [i64; 2], rests: Rests) -> PutWorld {
        PutWorld::taking(ground_kind, stranger_at, line, rests, None).expect("taken")
    }

    /// [`PutWorld::resting`], its take checking each carrier's reach of its grip when `side` is some (its carriers
    /// stood that far across their line from the frame, µm; #6152), or the take's refusal.
    fn taking(
        ground_kind: &str,
        stranger_at: Vec3,
        line: [i64; 2],
        rests: Rests,
        side: Option<i64>,
    ) -> R<PutWorld> {
        use replica::effects::{
            Body, Change, ChangeRec, Envelope, Part, Rest, fixture_bytes, schema_hash,
        };
        use replica::encode::{Value, decode, encode};
        use replica::rules::json::{self, Value as Json};
        use replica::world_model::{Kind, plain};
        let n = |s: &str| Name::new(s).expect("a name");
        let int = |v: i64| match u64::try_from(v) {
            Ok(v) => Value::Uint(v),
            Err(_) => Value::Nint((-1 - v) as u64),
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/construction");
        let entry = |file: &str| {
            json::parse(&std::fs::read_to_string(root.join(file)).expect("the entry"))
                .expect("json")
        };
        let frame = entry("rack_upright.json");
        let named = |e: &Json| e.get("kind").and_then(Json::str).expect("named").to_owned();
        let full = |plain: &str, k: u8| format!("{plain}@1220{:0>64}", format!("{k:x}"));
        let mut library = Vec::new();
        for f in std::fs::read_dir(&root).expect("the kinds") {
            let f = f.expect("an entry").path();
            if f.extension().is_some_and(|x| x == "json") {
                let e = entry(&f.file_name().unwrap().to_string_lossy());
                library.push((named(&e), e));
            }
        }
        library.sort_by(|a, b| a.0.cmp(&b.0));
        let carry = frame
            .get("children")
            .and_then(|c| c.get("crew")?.get("kind")?.str())
            .expect("the frame's crew");
        let (frame_k, crew_k) = (full(&named(&frame), 1), full(carry, 2));
        let (ground_k, body_k) = (full(ground_kind, 3), full("test:walker", 4));
        let holder_k = full("test:holder", 5);
        let mut mint = Minter::new(replica::ids::Scope([0x56; 16]));
        let mut id = || mint.mint().expect("an id");
        let (ground, part) = (id(), id());
        let (bodies, souls) = ([id(), id()], [id(), id()]);
        let (stranger, holder) = (id(), id());
        let outer = id();
        let names = [&ground_k, &frame_k, &crew_k, &body_k, &holder_k];
        let hash = replica::ids::Hash::of(replica::ids::Purpose::Fixture, b"souls/5612/1");
        let header = Header::read(
            &encode(&Value::Map(BTreeMap::from([
                (1, Value::Bytes(hash.to_bytes())),
                (2, Value::Bytes(schema_hash().to_bytes())),
                (3, Value::Bytes(ground.scope().0.to_vec())),
                (4, ground.to_value()),
                (5, Value::Uint(0)),
                (
                    6,
                    Value::Array(names.iter().map(|k| Value::Text(n(k))).collect()),
                ),
                (7, Value::Array(Vec::new())),
            ])))
            .expect("bytes"),
        )
        .expect("a header");
        let kind = |owner: &str, children: &[&str], slots| Kind {
            owner: owner.into(),
            children: children.iter().map(|c| plain(c).to_owned()).collect(),
            slots,
            hands: None,
            fields: Default::default(),
        };
        let none = BTreeMap::new;
        let takes = BTreeMap::from([(sim::activity::carry::SLOT, ["thing".to_owned()].into())]);
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::from([
                (
                    ground_k.clone(),
                    kind("place", &["thing", "body", &crew_k], none()),
                ),
                (frame_k.clone(), kind("thing", &[&crew_k], none())),
                (
                    holder_k.clone(),
                    kind(
                        "thing",
                        &["body", "thing"],
                        BTreeMap::from([(7, ["body".to_owned()].into())]),
                    ),
                ),
                (body_k.clone(), kind("family", &[], none())),
                (crew_k.clone(), kind("activity", &[], takes)),
            ]),
            souls: souls.iter().copied().collect(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        // The frame's boxes, as its entry states them.
        let Some(Json::Arr(boxes)) = frame.get("geometry").and_then(|g| g.get("solids_mm")) else {
            panic!("the frame's boxes")
        };
        let rows = boxes
            .iter()
            .map(|b| {
                let Json::Arr(b) = b else { panic!("a box") };
                let whole = |v: &Json| match v {
                    Json::Int(i) => int(i64::try_from(*i).expect("mm")),
                    v => panic!("{v:?}"),
                };
                let row = b.iter().map(whole).chain([int(5), int(0)]);
                Value::Array(row.collect())
            })
            .collect();
        let on = |at: Vec3| Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position: at,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        };
        let make = |node, kind: &str, at, fields| Change::Create {
            node,
            kind: n(kind),
            pose: on(at),
            audience: Audience::Everyone,
            fields,
        };
        let solids = BTreeMap::from([(sim::ground::scene::F_SOLIDS, Value::Array(rows))]);
        let mut changes = vec![make(part, &frame_k, Vec3::ZERO, solids)];
        for (k, b) in bodies.iter().enumerate() {
            let at = Vec3::new(20_000_000, 0, k as i64 * 2_000_000);
            changes.push(make(*b, &body_k, at, BTreeMap::new()));
        }
        // The holder's origin is off the body, so only its whole way up to the ground says where the body is.
        let off = Vec3::new(-300_000, 500_000, 0);
        let row = [7, off.x / 1000, off.y / 1000, off.z / 1000];
        let point = Value::Array(vec![Value::Array(row.map(int).to_vec())]);
        let fields = match rests {
            Rests::Slot => BTreeMap::from([(sim::ground::scene::F_SLOTS, point)]),
            Rests::Aloft => {
                use replica::schedule::course::{Course, Shape, Station};
                // Between two stations far from where it was placed, under way from the start.
                let station = |x| Station {
                    at: Vec3::new(x, 0, 0),
                    dwell: 10_000_000,
                };
                let course = Course {
                    stations: vec![station(-500_000_000), station(-400_000_000)],
                    shape: Shape::ThereAndBack,
                    speed: 1_000_000,
                    t0: 0,
                    within: 1_000_000_000,
                    going: Default::default(),
                };
                BTreeMap::from([(replica::schedule::F_COURSE, course.to_value())])
            }
            _ => BTreeMap::new(),
        };
        let (slot, support) = match rests {
            Rests::Slot | Rests::SeatOfNoPoint | Rests::Aloft => (Some(7), Support::Slot),
            _ => (
                None,
                Support::Surface {
                    surface: holder,
                    height: 0,
                },
            ),
        };
        let pose = match rests {
            Rests::Ground | Rests::Moving(_) => on(stranger_at),
            _ => Pose {
                frame: Frame { node: holder, slot },
                position: if slot.is_some() { Vec3::ZERO } else { off },
                orientation: Quat::IDENTITY,
                support,
            },
        };
        if pose.frame.node == holder {
            let at = Vec3::new(
                stranger_at.x - off.x,
                stranger_at.y - off.y,
                stranger_at.z - off.z,
            );
            match rests {
                Rests::Within => {
                    changes.push(make(outer, &holder_k, at, BTreeMap::new()));
                    changes.push(Change::Create {
                        node: holder,
                        kind: n(&holder_k),
                        pose: Pose {
                            frame: Frame {
                                node: outer,
                                slot: None,
                            },
                            position: Vec3::ZERO,
                            orientation: Quat::IDENTITY,
                            support: Support::Surface {
                                surface: outer,
                                height: 0,
                            },
                        },
                        audience: Audience::Everyone,
                        fields,
                    });
                }
                _ => changes.push(make(holder, &holder_k, at, fields)),
            }
        }
        changes.push(Change::Create {
            node: stranger,
            kind: n(&body_k),
            pose,
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        });
        if let Rests::Moving(speed) = rests {
            changes.push(Change::Motion(HandOff {
                node: stranger,
                at: 0,
                from: Owner::Mover,
                to: Owner::Mover,
                pose,
                linear: Vec3::new(speed, 0, 0),
                angular: Vec3::ZERO,
            }));
        }
        let first = Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: ground,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        };
        let first = Part::read(
            &encode(&Value::Map(BTreeMap::from([
                (1, Value::Bytes(header.hash().to_bytes())),
                (2, Value::Array(vec![first.to_value()])),
            ])))
            .expect("bytes"),
        )
        .expect("a part");
        let mut tree = Tree::start(ground, n(&ground_k));
        tree.commit(&header, &first, &rules).expect("the ground");

        // Two bodies with hands, and the crew they make (B5), each role taking its body's hands.
        let families = include_str!("../../../replica/fixtures/bodies/families.diag");
        let Value::Array(families) = decode(&fixture_bytes(families).expect("bytes"))
            .expect("decodes")
            .value
        else {
            panic!("a list")
        };
        let family = families
            .iter()
            .map(|f| replica::bodies::Family::from_value(f).expect("a family"))
            .find(|f| {
                let hands = replica::bodies::Class::Manipulator;
                f.resources.iter().any(|r| r.class == hands)
            })
            .expect("a family with hands");
        let far = 100_000;
        let corners = vec![
            [-far, 0, -far],
            [far, 0, -far],
            [far, 0, far],
            [-far, 0, far],
        ];
        let surface = sim::mover::Surface::new(
            ground,
            vec![sim::ground::Piece {
                outline: vec![corners.clone()],
                vertices: corners,
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let mut c = sim::controller::Controller::new();
        for (k, b) in bodies.iter().enumerate() {
            let at = Vec3::new(20_000_000, 0, k as i64 * 2_000_000);
            let frame = Frame {
                node: ground,
                slot: None,
            };
            let placed = surface.place(*b, frame, at, Quat::IDENTITY);
            c.add(family.clone(), placed.expect("placed"))
                .expect("added");
        }
        let roles = ["test:front", "test:back"];
        let hands = Value::Map(BTreeMap::from([(1, Value::Uint(1)), (2, Value::Uint(2))]));
        let role = |r: &str| {
            Value::Map(BTreeMap::from([
                (1, Value::Text(n(r))),
                (2, Value::Text(n(&format!("{r}-place")))),
                (3, Value::Array(vec![hands.clone()])),
            ]))
        };
        let crew_kind = replica::activity::ActivityKind::from_value(&Value::Map(BTreeMap::from([
            (1, Value::Text(n(&crew_k))),
            (2, Value::Uint(1)),
            (3, Value::Array(roles.iter().map(|r| role(r)).collect())),
            (4, Value::Uint(600_000_000)),
            (5, Value::Uint(400_000)),
        ])))
        .expect("the crew's kind");
        let library = Json::Obj(library);
        let next = tree.next();
        let mut acts = Activities::new(header.clone(), rules.clone(), next, vec![crew_kind]);
        acts.structure = Structure::from_entries(&library);
        let ask = |k: usize, mint: &mut Minter| sim::activity::Ask {
            soul: souls[k],
            intent: mint.mint().expect("an id"),
            at: 1_000,
        };
        let a = ask(0, &mut mint);
        let crew = acts
            .propose(&mut tree, &mut mint, a, &n(&crew_k), ground)
            .expect("proposed");
        for k in 0..2 {
            acts.next = tree.next();
            let a = ask(k, &mut mint);
            acts.join(
                &mut tree,
                &mut mint,
                &mut c,
                a,
                bodies[k],
                crew,
                &n(roles[k]),
                1,
            )
            .expect("joined");
        }
        acts.next = tree.next();
        let a = ask(0, &mut mint);
        acts.start(&mut tree, &mut c, a, crew).expect("started");
        let mut asm = Assembly::new(header, rules, Structure::from_entries(&library));
        let by = (mint.mint().expect("an id"), souls[0]);
        let across = side.unwrap_or(0);
        let (f, b) = (
            Vec3::new(line[0], 0, line[1] + across),
            Vec3::new(-line[0], 0, -line[1] + across),
        );
        let (load, grips) = (
            Load::of(&frame).expect("a load"),
            grips::grips_of(&frame).expect("grips"),
        );
        let stood = |body, feet| Stood {
            body,
            feet,
            more: 0,
            reach: 2_060_000,
        };
        let reach = side.map(|_| Crew {
            grips: &grips,
            load: &load,
            front: stood(bodies[0], f),
            back: stood(bodies[1], b),
            sides: &[],
        });
        let taken = asm.take(
            &mut tree,
            &acts,
            &mut mint,
            2_000,
            by,
            crew,
            part,
            (f, b),
            ground,
            false,
            2_060_000,
            reach.as_ref(),
        );
        let taken = taken?;
        let (turn, straight) = (taken.to.1, taken.held);
        let mut witnesses = sim::controller::Controller::new();
        let standing = Frame {
            node: ground,
            slot: None,
        };
        for (body, x, z) in [
            (bodies[0], 5_980_000, 0),
            (bodies[1], 4_020_000, 0),
            (stranger, 5_000_000, 1_500_000),
        ] {
            let feet = surface
                .place(body, standing, Vec3::new(x, 0, z), Quat::IDENTITY)
                .unwrap();
            witnesses.add(family.clone(), feet).unwrap();
        }
        Ok(PutWorld {
            load,
            witnesses,
            tree,
            acts,
            asm,
            mint,
            ground,
            crew,
            bodies,
            stranger,
            holders: [holder, outer],
            lies: false,
            height_mm: 1_750,
            open: true,
            line,
            turn,
            rise: [0, 0],
            now: 3_000,
            straight,
            given: None,
        })
    }

    /// The point `out` µm from the put's middle on the crew's line, toward its front (its back when less than 0).
    fn on_line(&self, out: i64) -> Vec3 {
        let far = |v: i64| (i128::from(v) * i128::from(out) / 1_000_000) as i64;
        Vec3::new(5_000_000 + far(self.line[0]), 0, far(self.line[1]))
    }

    /// The front's and the back's places with the span `span`, as the put works them out: half of it either way
    /// along the node's own line where the set-in ends, turned as the frame is held.
    fn places(&self, span: i64) -> [Vec3; 2] {
        [1, -1].map(|s| {
            let o = self
                .turn
                .rotate(Vec3::new(s * (span / 2), 0, 0))
                .expect("a place");
            Vec3::new(5_000_000 + o.x, 0, o.z)
        })
    }

    /// The crew, its span `span` and its front and back standing `feet` µm from the frame's middle on its line,
    /// puts the frame at a point 5 m east, its node straight above it, over ground every walk is open on.
    fn put(&mut self, span: i64, feet: [i64; 2]) -> R<Vec<Walk>> {
        self.put_at(span, feet, Vec3::new(5_000_000, 0, 0))
    }

    /// Asked again each tick while its search goes on (#9186), as the world asks it.
    fn put_at(&mut self, span: i64, feet: [i64; 2], at: Vec3) -> R<Vec<Walk>> {
        loop {
            let r = self.put_once(span, feet, at);
            self.asm
                .put_ended(self.crew, r.as_ref().err().map(|r| r.name));
            if !r.as_ref().is_err_and(|r| r.name == SEARCHING) {
                return r;
            }
            self.now += 50_000;
        }
    }

    fn put_once(&mut self, span: i64, feet: [i64; 2], at: Vec3) -> R<Vec<Walk>> {
        // Held at its carrying height over the middle of its two carriers' levels, as a carry holds it
        // (`Carry::pose_at`): on a slope neither carrier's hold is far below its feet (#5434).
        let level = (self.rise[0] + self.rise[1]) / 2;
        let node = (
            Vec3::new(5_000_000, level + sim::activity::carry::STAND_LIFT, 0),
            self.turn,
        );
        let end = [1, -1];
        let back = conj(self.turn).expect("a turn");
        let carriers: Vec<Carrier> = (0..2)
            .map(|k| Carrier {
                hands: None,
                body: self.bodies[k],
                feet: Vec3 {
                    y: self.rise[k],
                    ..self.on_line(end[k] * feet[k])
                },
                more: 0,
                reach: 2_060_000,
                grip: back
                    .rotate(Vec3::new(end[k] * EDGE, 900_000, 0))
                    .expect("a hold"),
            })
            .collect();
        let places: Vec<(Id, Vec3)> = (0..2)
            .map(|k| (self.bodies[k], Vec3::new(end[k] * (span / 2), 0, 0)))
            .collect();
        let by = (
            self.mint.mint().expect("an id"),
            self.mint.mint().expect("an id"),
        );
        self.asm
            .put(
                &mut self.tree,
                &self.acts,
                &self.mint,
                self.now,
                by,
                self.crew,
                (self.ground, None, Some(at)),
                None,
                2_060_000,
                node,
                self.ground,
                feet[0] + feet[1],
                &carriers,
                &places,
                &|_, _, _| true,
                None,
                &Around {
                    level: &|_| true,
                    body: &|b| {
                        let build = replica::kinds::sizes::Build {
                            height_mm: self.height_mm,
                            ..replica::kinds::sizes::Build::STANDARD
                        };
                        (b == self.stranger).then_some((self.lies, build))
                    },
                    clear: &|_, _, _, _| self.open,
                    points: &|_, _, slot| {
                        self.given
                            .map(|at| sim::setdown::Given { at, stand: at })
                            .filter(|_| slot == 7)
                    },
                },
            )
            .map(|(_, walks)| walks)
    }

    /// How far from the frame's middle each carrier ends by `walks`, µm, along its line (front, back).
    fn ends(&self, feet: [i64; 2], walks: &[Walk]) -> [i64; 2] {
        [0, 1].map(|k| {
            walks
                .iter()
                .find(|w| w.body == self.bodies[k])
                .map_or(feet[k], |w| (w.to.x - 5_000_000).abs())
        })
    }
}

/// #5612: the search alone: the first clear point out from the first base in the cut, 10 mm at a time, at most
/// [`STEP_OUT`] beyond it; a base clear of the cut, or on the middle, is passed over; each check refuses a point,
/// never the search; none beyond the cap. No hold to reach, no reach asked.
#[test]
fn clear_out_takes_the_first_point_that_passes_every_check_within_its_cap() {
    let middle = Vec3::new(1_000_000, 0, 2_000_000);
    let at = |d: i64| Vec3::new(middle.x + d, 0, middle.z);
    let from = |p: Vec3| dist(Vec3::new(p.x, 0, p.z), middle);
    let yes = |_: Vec3| Ok(true);
    let cut = |edge: i64| move |p: Vec3| Ok(from(p) < edge);
    let go = |bases: &[Vec3], edge: i64| {
        clear_out(middle, bases, &cut(edge), Some(&|_| true), &yes).expect("read")
    };
    assert_eq!(go(&[at(935_000)], 952_001), Some(at(955_000)));
    assert_eq!(go(&[at(-935_000)], 952_001), Some(at(-955_000)));
    // Exactly the cap, and a micrometre past it.
    assert_eq!(go(&[at(852_001)], 952_001), Some(at(952_001)));
    assert_eq!(go(&[at(852_000)], 952_001), None);
    // A base that is clear, or on the middle, gives no step: the next one does.
    assert_eq!(go(&[at(960_000)], 952_001), None);
    assert_eq!(
        go(&[at(960_000), middle, at(940_000)], 952_001),
        Some(at(960_000))
    );
    // Any line out, never farther beyond its base than the cap.
    let base = Vec3::new(middle.x - 560_001, 0, middle.z + 730_003);
    let p = go(&[base], 990_000).expect("a point");
    assert!((990_000..=1_020_100).contains(&from(p)), "{p:?}");
    assert!(dist(base, p) <= STEP_OUT, "{p:?}");
    // Out of reach, or not to be walked to: the next point out is tried, and no check is asked of a base.
    let asked = std::cell::RefCell::new(Vec::new());
    let walked = |p: Vec3| {
        asked.borrow_mut().push(from(p));
        Ok(from(p) >= 975_000)
    };
    let reaches = |p: Vec3| from(p) <= 980_000;
    let p = clear_out(
        middle,
        &[at(935_000)],
        &cut(952_001),
        Some(&reaches),
        &walked,
    );
    assert_eq!(p, Ok(Some(at(975_000))));
    assert_eq!(*asked.borrow(), [955_000, 965_000, 975_000]);
    let near = |p: Vec3| from(p) <= 950_000;
    let none = clear_out(middle, &[at(935_000)], &cut(952_001), Some(&near), &yes);
    assert_eq!(none, Ok(None), "out of reach before it is clear");
    let free = clear_out(middle, &[at(935_000)], &cut(952_001), None, &yes);
    assert_eq!(free, Ok(Some(at(955_000))), "no hold to reach");
    // What cannot be read is refused, never taken as clear.
    let unread = |_: Vec3| Err(refusal("seating.unread", "no such ground"));
    let r = clear_out(middle, &[at(935_000)], &unread, None, &yes);
    assert_eq!(r.expect_err("unread").name, "seating.unread");
}

/// #7187, on the shade's bent (an assembly that is not a rack), at the engine's own reading in the stuck take-down:
/// a 1.8 m bent put back upright where it stood, its back carrier's place 0.66 m along it from its middle and 0.34 m
/// beside it, inside the ground's cut round the bent's west post (`cut_round`, a body's radius and the room). Out
/// along the line from the middle the cut runs on past the cap; the line turned 15° away from the bent clears it,
/// 80 mm out. A cut its own line leaves within the cap is left on that line: nothing turned is tried.
#[test]
fn clear_out_turns_its_line_when_a_carrier_beside_a_long_parts_end_is_still_inside_at_the_cap() {
    let middle = Vec3::new(10_000_000, 0, 13_500_000);
    let post = [
        [9_100_000, 13_450_000],
        [9_200_000, 13_450_000],
        [9_200_000, 13_550_000],
        [9_100_000, 13_550_000],
    ];
    let cut = |p: Vec3| {
        Ok(sim::ground::cut_round(
            &post,
            [p.x, p.z],
            sim::ground::HUMAN_RADIUS,
        ))
    };
    let base = Vec3::new(9_338_956, 0, 13_161_261);
    let (dx, dz) = (base.x - middle.x, base.z - middle.z);
    let len = (dx.pow(2) + dz.pow(2)).isqrt();
    let radial = |d: i64| Vec3::new(base.x + dx * d / len, 0, base.z + dz * d / len);
    assert_eq!(cut(base), Ok(true), "its place inside the cut");
    assert_eq!(
        cut(radial(STEP_OUT)),
        Ok(true),
        "still inside at the cap on its own line"
    );
    let yes = |_: Vec3| Ok(true);
    let p = clear_out(middle, &[base], &cut, Some(&|_| true), &yes)
        .expect("read")
        .expect("a point out");
    let (c, sn) = (
        i64::try_from(TURNS[0].0).unwrap(),
        i64::try_from(TURNS[0].1).unwrap(),
    );
    let (tx, tz) = (
        (dx * c - dz * sn) / 1_000_000,
        (dx * sn + dz * c) / 1_000_000,
    );
    let tl = (tx.pow(2) + tz.pow(2)).isqrt();
    let turned = |d: i64| Vec3::new(base.x + tx * d / tl, 0, base.z + tz * d / tl);
    assert!(
        dist(p, turned(80_000)) <= 2,
        "80 mm out on its line turned 15°: {p:?}"
    );
    assert_eq!(cut(p), Ok(false), "{p:?}");
    assert!(dist(base, p) <= STEP_OUT, "{p:?}");
    assert!(p.z < base.z, "away from the bent: {p:?}");
    let short = |p: Vec3| Ok(dist(p, middle) < 760_000);
    let q = clear_out(middle, &[base], &short, Some(&|_| true), &yes)
        .expect("read")
        .expect("a point");
    assert!(
        dist(q, radial(dist(base, q))) <= 2,
        "on its own line: {q:?}"
    );
}

/// #7230: the step rule judges a carrier by its own size class, as the walkers' map does. Beside a trestle's leg (a
/// post of a holder that is not a rack), a large carrier (0.5 m) is still inside the leg's cut where a standard body
/// is stepped clear, so it is stepped further out, clear of its own class's cut; and a walk past a rail a standard
/// body passes is not clear for it.
#[test]
fn a_large_carrier_is_stepped_clear_of_its_own_classes_cut() {
    use replica::kinds::sizes::{Build, Size};
    let body = Id::new(replica::ids::Scope([0x72; 16]), 1).expect("an id");
    let of = |size: Size| Build {
        size,
        ..Build::STANDARD
    };
    let (large, standard) = (of(Size::Large), of(Size::Standard));
    let as_large = Around {
        level: &|_| true,
        body: &|_| Some((false, large)),
        clear: &|_, _, _, _| true,
        points: &|_, _, _| None,
    };
    let as_standard = Around {
        level: &|_| true,
        body: &|_| Some((false, standard)),
        clear: &|_, _, _, _| true,
        points: &|_, _, _| None,
    };
    let unknown = Around {
        level: &|_| true,
        body: &|_| None,
        clear: &|_, _, _, _| true,
        points: &|_, _, _| None,
    };
    assert_eq!(radius_of(&as_large, body), 500);
    assert_eq!(radius_of(&as_standard, body), sim::ground::HUMAN_RADIUS);
    assert_eq!(
        radius_of(&unknown, body),
        sim::ground::HUMAN_RADIUS,
        "no build: standard"
    );
    // The leg, 0.1 m square, west of the carrier; the crew's middle further west, so its line out runs east.
    let leg = [
        [9_100_000, 13_450_000],
        [9_200_000, 13_450_000],
        [9_200_000, 13_550_000],
        [9_100_000, 13_550_000],
    ];
    let middle = Vec3::new(8_000_000, 0, 13_500_000);
    let cut = |around: &Around| {
        let r = radius_of(around, body);
        move |p: Vec3| Ok(sim::ground::cut_round(&leg, [p.x, p.z], r))
    };
    let (large_cut, standard_cut) = (cut(&as_large), cut(&as_standard));
    let yes = |_: Vec3| Ok(true);
    let out = |base: Vec3, inside: &dyn Fn(Vec3) -> R<bool>| {
        clear_out(middle, &[base], inside, Some(&|_| true), &yes).expect("read")
    };
    // 0.3 m from the leg's face: a standard body steps just clear; a large one is still inside its own class's cut
    // there and at every point within the cap, so it has no step and the put would be refused by the rule.
    let near = Vec3::new(9_500_000, 0, 13_500_000);
    assert_eq!(
        standard_cut(near),
        Ok(true),
        "its place inside a standard body's cut"
    );
    let s = out(near, &standard_cut).expect("a standard body's point out");
    assert_eq!(
        large_cut(s),
        Ok(true),
        "a standard body's step leaves a large one inside: {s:?}"
    );
    assert_eq!(
        out(near, &large_cut),
        None,
        "no step clear of a large body's cut within the cap"
    );
    // 0.5 m from the face: clear for a standard body, which is not stepped; a large one is stepped out of its cut.
    let far = Vec3::new(9_700_000, 0, 13_500_000);
    assert_eq!(standard_cut(far), Ok(false), "no step for a standard body");
    assert_eq!(out(far, &standard_cut), None);
    let l = out(far, &large_cut).expect("a large body's point out");
    assert_eq!(
        large_cut(l),
        Ok(false),
        "clear of its own class's cut: {l:?}"
    );
    assert!(
        l.x > far.x && dist(far, l) <= STEP_OUT,
        "out along its line, within the cap: {l:?}"
    );
    // The trestle's rail, 2 mm thick and 0.7 m up, 0.4 m beside the walk: clear for a standard body, not a large one.
    let rail = Fixed::with_heights(
        vec![[
            [400_000, -900_000],
            [402_000, -900_000],
            [402_000, 900_000],
            [400_000, 900_000],
        ]],
        vec![[700_000, 760_000]],
    );
    let (a, b) = (Vec3::ZERO, Vec3::new(0, 0, 100_000));
    assert!(walk_clear(&rail, a, b, radius_of(&as_standard, body)));
    assert!(!walk_clear(&rail, a, b, radius_of(&as_large, body)));
}

/// #5612: a crew whose places are both inside the ground its frame is cut round, at the engine's own readings of
/// the stuck starts. The put is admitted, each carrier inside the cut walked to the first point clear of it on its
/// line, 10 mm at a time out from its place.
#[test]
fn a_put_steps_its_carriers_out_of_the_cut_when_their_places_are_in_it() {
    let cases = [
        // span, where the front and the back stand, where each ends
        (1_870_000, [914_000, 946_300], [955_000, 955_000]),
        (1_870_000, [906_000, 960_000], [955_000, 960_000]),
        (1_843_540, [900_600, 933_300], [961_770, 961_770]),
    ];
    let mut looped = Vec::new();
    for (span, feet, want) in cases {
        let mut w = PutWorld::new();
        let before = w.tree.to_state();
        match w.put(span, feet) {
            Ok(walks) => assert_eq!(w.ends(feet, &walks), want, "span {span}: {walks:?}"),
            Err(r) => {
                // Asked again and again, nothing having moved: the same answer, nothing written.
                for _ in 0..2 {
                    assert_eq!(w.put(span, feet).expect_err("again"), r);
                }
                assert_eq!(w.tree.to_state(), before, "a refused put writes nothing");
                assert!(!w.asm.busy(w.crew), "and nobody is set moving");
                looped.push(format!("span {span}, feet {feet:?}: 3 times {r:?}"));
            }
        }
    }
    assert!(looped.is_empty(), "refused: {looped:#?}");
}

/// The stuck put's span and feet, and how far out its front is stepped (the second of the diagnosis's starts: its
/// back is clear of the cut already, so only the front walks).
const STUCK: (i64, [i64; 2], i64) = (1_870_000, [906_000, 960_000], 955_000);

#[test]
fn i9363_a_stale_or_interrupted_passage_cannot_hold_up_a_pickup() {
    let mut w = PutWorld::new();
    let walk = w.put(STUCK.0, STUCK.1).unwrap()[0];
    let key = w.crew;
    let load = w.asm.setting[&key].part;
    let ground = w.ground;
    let active = |asm: &Assembly| asm.passing(key, load, ground, walk);
    assert!(active(&w.asm));
    assert!(!w.asm.passing(
        key,
        load,
        ground,
        Walk {
            to: walk.from,
            ..walk
        }
    ));
    assert!(!w.asm.passing(key, ground, ground, walk));
    assert!(!w.asm.passing(key, load, key, walk));
    w.asm.setting.get_mut(&key).unwrap().halted = true;
    assert!(!active(&w.asm));
    let s = w.asm.setting.get_mut(&key).unwrap();
    s.halted = false;
    s.blocked = Some(refusal(OCCUPIED, "incoming").into());
    assert!(!active(&w.asm));
    let mut placement = w.asm.setting.remove(&key).unwrap();
    placement.blocked = None;
    w.asm.committing.insert(key, placement);
    assert!(!active(&w.asm));
}

/// Where a body stands `out` µm beyond the front's new point on its line, and `side` µm off it.
fn beyond(out: i64, side: i64) -> Vec3 {
    Vec3::new(5_000_000 + STUCK.2 + out, 0, side)
}

/// #7579: the point a carrier walks to for a take again is the first on its own line, out or in, that is clear of
/// its class's cut, in reach of its hold and walkable from where it stands, and 50 mm further out when that is too;
/// none when no point within 1 m is. Each refusal's next names it, else the class that would fit, else another
/// place: never the same put first.
#[test]
fn a_retake_point_is_the_first_clear_point_on_the_carriers_line() {
    let mid = Vec3::new(0, 0, 0);
    let base = Vec3::new(1_000_000, 0, 0);
    let inside_to = |r: i64| move |p: Vec3| -> R<bool> { Ok(p.x.abs() < r) };
    let yes = |_: Vec3| true;
    let got = retake_point(mid, base, &inside_to(1_150_000), &yes, &yes).unwrap();
    assert_eq!(
        got,
        Some(Vec3::new(1_200_000, 0, 0)),
        "clear, and 50 mm more"
    );
    let near = |p: Vec3| p.x <= 1_160_000;
    let got = retake_point(mid, base, &inside_to(1_150_000), &near, &yes).unwrap();
    assert_eq!(
        got,
        Some(Vec3::new(1_150_000, 0, 0)),
        "the 50 mm more out of reach"
    );
    let wall = |p: Vec3| p.x <= 1_100_000;
    assert_eq!(
        retake_point(mid, base, &inside_to(1_150_000), &yes, &wall).unwrap(),
        None,
        "no walkable point clear of the cut"
    );
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
    let (crew, part, a, b) = (id(9), id(1), id(2), id(3));
    let (c, p, sa, sb) = (show(crew), show(part), show(a), show(b));
    let again = format!("{c} 5.000,0.000");
    let to = Vec3::new(6_005_000, 0, -1_500_000);
    assert_eq!(
        retake_words(crew, part, &again, &[(a, Ok(to))]),
        format!(
            "next: carry set-down {c}, then {sa} walk to 6.005,-1.500, then part take {c} {p}, then the same put"
        )
    );
    let small = Err(Some(replica::kinds::sizes::Size::Small));
    assert_eq!(
        retake_words(crew, part, &again, &[(a, Ok(to)), (b, small)]),
        format!(
            "next: carry set-down {c}; {sb} cannot stand clear of it there: a small body would, in its place"
        )
    );
    assert_eq!(
        retake_words(crew, part, &again, &[(b, Err(None))]),
        format!(
            "next: carry {c} to another place, then part put there: no body of any class can stand clear of it \
             at {again}"
        )
    );
}

/// What [`STUCK`]'s put says with nothing let through: its refusal, and a next that is not the same put (#7579): set
/// down, the front walks to where it would stand clear of the cut, and the crew takes the part again.
fn refused_as_before(w: &mut PutWorld, why: &str) {
    let (span, feet, _) = STUCK;
    let before = w.tree.to_state();
    let r = w.put(span, feet).expect_err(why);
    assert_eq!(r.name, "site.occupied", "{why}");
    let (body, part, crew) = (show(w.bodies[0]), show(w.asm.held[&w.crew]), show(w.crew));
    let said = format!(
        "{body} holds {part} and would stand where it goes (at 5.906,0.000 m; its place 5.935,0.000 m); next: \
         carry set-down {crew}, then {body} walk to 6.005,0.000, then part take {crew} {part}, then the same put"
    );
    assert_eq!(r.detail, said, "{why}");
    // #8717: its own carrier is the body in the part's way, and the refusal states it.
    let its = Some(Tested::Body(w.bodies[0]));
    assert_eq!(w.asm.tested(w.crew, &r), its, "{why}");
    assert_eq!(w.tree.to_state(), before, "{why}: nothing written");
    assert!(!w.asm.busy(w.crew), "{why}: nobody set moving");
}

/// #8717: a body that stands where the part goes stops the put, and the refusal states that body, so its wait has an
/// end ([`Stall::of`]). One in a closed container is never named: the outermost container is, as a thing at rest.
#[test]
fn a_body_where_the_part_goes_is_stated_and_never_named_out_of_a_closed_container() {
    let (span, feet, _) = STUCK;
    let there = Vec3::new(5_000_000, 0, 0);
    for (rests, closed) in [
        (Rests::Ground, true),
        (Rests::Within, false),
        (Rests::Within, true),
    ] {
        let line = [1_000_000, 0];
        let mut w = PutWorld::resting(sim::ground::scene::GROUND, there, line, rests);
        if closed {
            w.asm.closed = ["test:holder".to_owned()].into();
        }
        let r = w.put(span, feet).expect_err("somebody stands there");
        assert_eq!(r.name, OCCUPIED, "{rests:?}: {r:?}");
        let (who, tested) = if closed && matches!(rests, Rests::Within) {
            let outer = *w.holders.last().expect("a holder");
            let thing = Some(outer);
            (
                outer,
                Tested::AtRest {
                    thing,
                    loose: false,
                },
            )
        } else {
            (w.stranger, Tested::Body(w.stranger))
        };
        let part = show(w.asm.held[&w.crew]);
        assert!(
            r.detail.starts_with(&format!(
                "{} stands where {part} would be; next: ",
                show(who)
            )),
            "{rests:?}: {r:?}"
        );
        assert_eq!(w.asm.tested(w.crew, &r), Some(tested), "{rests:?}");
        assert!(Stall::of(Some(tested)).1 <= STALLED_CLEARABLE);
    }
}

/// #7187: [`STUCK`]'s front, the first clear point on its own line a micrometre too near the body at `body`, steps
/// on that line turned instead ([`clear_out`]): off its own line, within the cap of its place, and at least `room`
/// from the body on the plan. The back, clear already, stays.
fn turned_clear_of(w: &mut PutWorld, body: Vec3, room: i64, why: &str) {
    let (span, feet, _) = STUCK;
    let walks = w.put(span, feet).unwrap_or_else(|r| panic!("{why}: {r:?}"));
    assert_eq!(w.ends(feet, &walks)[1], feet[1], "{why}: the back stays");
    let front = walks
        .iter()
        .find(|k| k.body == w.bodies[0])
        .unwrap_or_else(|| panic!("{why}: the front steps: {walks:?}"));
    let place = Vec3::new(5_935_000, 0, 0);
    assert_ne!(front.to.z, 0, "{why}: off its own line: {front:?}");
    assert!(
        on_plan(place, front.to) <= i128::from(STEP_OUT),
        "{why}: within the cap: {front:?}"
    );
    assert!(
        on_plan(body, front.to) >= i128::from(room),
        "{why}: kept its room: {front:?}"
    );
}

/// #5612: a step goes exactly as far as its cap, and no further: just inside it and exactly at it the put goes in;
/// a micrometre past it, and from 851.770 mm out, it is refused as before, its next and all, and nobody moves. From
/// there the furthest point is 0.231 mm short of the cut's edge. It is the place of a 1.703541 m span, which a test
/// got by sending the carriers 840 mm out, not of a client's take: the shortest recorded on #5612 is 1.844619 m.
#[test]
fn a_put_steps_a_carrier_to_its_cap_and_no_further() {
    for (place, want) in [(853_000, 953_000), (852_002, 952_002), (852_001, 952_001)] {
        let mut w = PutWorld::new();
        let feet = [place, place];
        let walks = w.put(2 * place, feet).expect("within the cap");
        assert_eq!(w.ends(feet, &walks), [want, want], "{place}: {walks:?}");
        assert!(walks.iter().all(|k| on_plan(k.from, k.to) == 100_000));
    }
    // #7579: past the cap, each walks to where it stands clear of the cut and 50 mm more, and the crew takes again.
    for (place, at, front, back) in [
        (852_000, "5.852", "6.012", "3.988"),
        (851_770, "5.851", "6.011", "3.988"),
    ] {
        let mut w = PutWorld::new();
        let before = w.tree.to_state();
        let r = w.put(2 * place, [place, place]).expect_err("past the cap");
        let (body, part, crew) = (show(w.bodies[0]), show(w.asm.held[&w.crew]), show(w.crew));
        let other = show(w.bodies[1]);
        let said = format!(
            "{body} holds {part} and would stand where it goes (at {at},0.000 m; its place {at},0.000 m); next: \
             carry set-down {crew}, then {body} walk to {front},0.000, {other} walk to {back},0.000, then part \
             take {crew} {part}, then the same put"
        );
        assert_eq!(
            (r.name, r.detail.as_str()),
            ("site.occupied", said.as_str())
        );
        assert_eq!(w.tree.to_state(), before, "{place}: nothing written");
        assert!(!w.asm.busy(w.crew), "{place}: nobody set moving");
    }
}

/// #5612: a part held turned from its crew's line (by 1 and by 35 degrees), so its carriers' places are not on the
/// part's own line. A step is measured from the place itself: at the cap's edge, as the engine's own cut has it on
/// that line, a place 3 µm nearer goes in, stepped at most [`STEP_OUT`] from it; one 3 µm further off is refused,
/// and nobody moves (3 µm: a turned place is rounded to the micrometre on each axis). #7187: at 35 degrees the
/// further place's line turned clears the cut within the cap, so that put goes in too, each step still at most
/// [`STEP_OUT`] from its place; at 1 degree no turned line does either, and it is refused as before.
#[test]
fn a_step_from_a_turned_parts_place_is_never_past_its_cap() {
    for (line, turned) in [([999_848, 17_452], "1"), ([819_152, 573_576], "35")] {
        let w = PutWorld::made(Vec3::new(20_000_000, 0, 20_000_000), line);
        let cut = |out: i64| {
            let to = Frame {
                node: w.ground,
                slot: None,
            };
            let at = Vec3::new(5_000_000, 0, 0);
            let (r, p) = (sim::ground::HUMAN_RADIUS, w.on_line(out));
            let turn = Quat::IDENTITY;
            sim::ground::scene::cut_at(&w.tree, w.ground, w.asm.held[&w.crew], to, at, turn, r, p)
                .expect("the cut")
        };
        let (mut lo, mut hi) = (450_000, 1_200_000);
        assert!(cut(lo) && !cut(hi), "{turned} degrees");
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if cut(m) { lo = m } else { hi = m }
        }
        println!("turned {turned} degrees: clear from {hi} µm out on the line");
        for (off, goes) in [(3, true), (-3, false)] {
            let place = hi - STEP_OUT + off;
            let mut w = PutWorld::made(Vec3::new(20_000_000, 0, 20_000_000), line);
            let before = w.tree.to_state();
            let places = w.places(2 * place);
            let got = w.put(2 * place, [place, place]);
            let goes = goes || turned == "35";
            if !goes {
                let r = got.expect_err("past the cap");
                assert_eq!(r.name, "site.occupied", "{turned} degrees: {r:?}");
                assert_eq!(w.tree.to_state(), before, "nothing written");
                continue;
            }
            let walks = got.unwrap_or_else(|r| panic!("{turned} degrees: {r:?}"));
            assert_eq!(walks.len(), 2, "{turned} degrees: both step");
            for (k, place) in places.iter().enumerate() {
                let w = walks
                    .iter()
                    .find(|o| o.body == w.bodies[k])
                    .expect("its step");
                let far = on_plan(*place, w.to);
                println!("turned {turned} degrees, carrier {k}: {far} µm from its place");
                assert!(far <= i128::from(STEP_OUT), "{far} µm");
                if off > 0 {
                    assert!(far > i128::from(STEP_OUT) - 10, "to the cap: {far} µm");
                }
            }
        }
    }
}

/// #5612: a step is judged against the other bodies: one standing is kept two radii from, one lying its whole
/// height more whichever way it lies, by its own height; a Soul standing 2 m away is in nobody's way. A carrier that
/// starts nearer than that may step away, never nearer.
#[test]
fn a_step_keeps_its_room_from_every_other_body() {
    let (span, feet, out) = STUCK;
    let put = |at: Vec3, lies: bool, height_mm: i64| {
        let mut w = PutWorld::with(at);
        (w.lies, w.height_mm) = (lies, height_mm);
        w
    };
    let goes = |mut w: PutWorld, why: &str| {
        let walks = w.put(span, feet).unwrap_or_else(|r| panic!("{why}: {r:?}"));
        assert_eq!(w.ends(feet, &walks), [out, feet[1]], "{why}");
    };
    // Standing: two radii, 560 mm, beyond the point.
    goes(
        put(beyond(560_000, 0), false, 1_750),
        "standing, just clear",
    );
    // #7187: a micrometre nearer, its own line's point is not taken; its line turned keeps the room.
    turned_clear_of(
        &mut put(beyond(559_999, 0), false, 1_750),
        beyond(559_999, 0),
        560_000,
        "standing in the way",
    );
    goes(put(beyond(2_000_000, 0), false, 1_750), "standing 2 m away");
    goes(
        put(beyond(0, 2_000_000), false, 1_750),
        "standing 2 m aside",
    );
    // Lying: its height and its radius from its node, and the carrier's radius: 2,310 mm for a body of 1.75 m.
    goes(put(beyond(2_310_000, 0), true, 1_750), "lying, just clear");
    turned_clear_of(
        &mut put(beyond(2_309_999, 0), true, 1_750),
        beyond(2_309_999, 0),
        2_310_000,
        "its head or feet may reach",
    );
    refused_as_before(
        &mut put(beyond(2_310_000, 0), true, 2_100),
        "a taller body's own height",
    );
    // Already nearer than its room, behind the front (it steps away) and beyond it (it would step nearer).
    goes(
        put(Vec3::new(5_900_000, 0, 400_000), false, 1_750),
        "a body 0.4 m beside the front, left behind",
    );
    refused_as_before(
        &mut put(beyond(300_000, 0), false, 1_750),
        "nearer than it starts",
    );
    // A body the controller does not have: never a guess.
    let mut w = put(beyond(5_000_000, 0), false, 1_750);
    w.stranger = w.bodies[0];
    refused_as_before(&mut w, "a body not known");
    // A box in the way, as the ground's geometry has it.
    let mut w = PutWorld::new();
    w.open = false;
    refused_as_before(&mut w, "a box in the way");
}

/// #5612: every other body counts, whatever its height. With the back's ground 0.4 m above the front's (a slope), a
/// body beside the back where it would step stops the put, on the back's level or on the front's, 0.4 m below it,
/// and so does one of any height far above or below either carrier. Height leaves nobody out on purpose: the two
/// carriers stand at different heights and each one's changes as it walks, so a body judged out by one carrier's
/// (as it once was, by the first's) could be where the other steps. What that costs is a refusal where a body is
/// straight above or below (on a deck over a carrier); the put is then refused as before. A body off to the side
/// stops nobody, at any height.
#[test]
fn a_step_keeps_its_room_from_a_body_at_its_own_height() {
    let (span, feet) = (1_870_000, [906_000, 906_000]);
    // 0.3 m beyond the back's first clear point, on its line; and 2 m to the side of it.
    let beside = |y: i64| Vec3::new(5_000_000 - 955_000 - 300_000, y, 0);
    let aside = |y: i64| Vec3::new(5_000_000 - 955_000, y, 2_000_000);
    let put = |rise: [i64; 2], at: Vec3, height_mm: i64| {
        let mut w = PutWorld::with(at);
        (w.rise, w.height_mm) = (rise, height_mm);
        let before = w.tree.to_state();
        let got = w.put(span, feet);
        if got.is_err() {
            assert_eq!(w.tree.to_state(), before, "nothing written");
            assert!(!w.asm.busy(w.crew), "nobody set moving");
        }
        got
    };
    let refused = |rise: [i64; 2], y: i64, height_mm: i64| {
        let why = format!("rise {rise:?}, a body {height_mm} mm tall with its feet at {y}");
        match put(rise, beside(y), height_mm) {
            Err(r) => assert_eq!(r.name, "site.occupied", "{why}"),
            Ok(walks) => panic!("{why}: the put goes in, stepping onto it: {walks:?}"),
        }
    };
    // #5434: the part ends on the front's level, and a hold is less than 0.5 m under its holder's feet: the back
    // stands 0.4 m up, not 2 m. A body's own height is still any (below).
    let high = 400_000;
    put([0, high], Vec3::new(20_000_000, 0, 20_000_000), 1_750).expect("nobody near");
    refused([0, 0], 0, 1_750);
    refused([0, high], high, 1_750);
    refused([0, high], 0, 1_750);
    for height_mm in [1_750, 5_000, 20_000] {
        for rise in [[0, 0], [0, high], [high, 0]] {
            for y in [
                -30_000_000,
                -5_000_001,
                -1_750_000,
                0,
                1_800_000,
                30_000_000,
            ] {
                refused(rise, y, height_mm);
                put(rise, aside(y), height_mm).expect("a body 2 m to the side, at any height");
            }
        }
    }
}

/// #9963: how high a place is, is counted from where the crew stands, as a take counts it. At the crew's feet the
/// frame is put in wherever that is: on level ground, on a deck 2 m up, on a floor 3 m up, on a hill, in a hollow, and
/// between two carriers whose ground is not level. A place higher over their feet than they reach is refused in all
/// of them, as it is on level ground.
#[test]
fn i9963_a_place_is_as_high_as_it_is_over_the_crews_feet() {
    let put = |rise: [i64; 2], over: i64| {
        let mut w = PutWorld::new();
        w.rise = rise;
        let before = w.tree.to_state();
        let level = (rise[0] + rise[1]) / 2;
        let got = w.put_at(
            1_870_000,
            [906_000, 906_000],
            Vec3::new(5_000_000, level + over, 0),
        );
        if got.is_err() {
            assert_eq!(w.tree.to_state(), before, "nothing written");
        }
        got.map(|_| ()).map_err(|r| (r.name, r.detail))
    };
    let grounds = [
        ("level ground", [0, 0]),
        ("a deck", [2_010_000, 2_010_000]),
        ("a floor", [3_000_000, 3_000_000]),
        ("a hill", [40_000_000, 40_000_000]),
        ("a hollow", [-3_000_000, -3_000_000]),
        ("a slope", [4_800_000, 5_200_000]),
    ];
    let high = put([0, 0], 2_100_000).expect_err("beyond their reach").0;
    for (on, rise) in grounds {
        let (feet, over) = (put(rise, 0), put(rise, 2_100_000));
        println!("K9963 {on}: at their feet {feet:?}; 2.1 m over them {over:?}");
        assert_eq!(feet, Ok(()), "{on}: at their feet");
        assert_eq!(over.map_err(|r| r.0), Err(high), "{on}: beyond their reach");
    }
}

/// #9963: the end of a raise stands its part up at the part's own foot, however high its ground is.
#[test]
fn i9963_a_raises_end_stands_the_part_up_on_any_ground() {
    for up in [0, 3_000_000, 40_000_000, -3_000_000] {
        let mut w = PutWorld::new();
        let part = w.asm.held[&w.crew];
        let by = (w.mint.mint().expect("an id"), w.mint.mint().expect("an id"));
        let at = (Vec3::new(5_000_000, up, 0), w.turn);
        let got = w.asm.settle(
            &mut w.tree,
            &w.acts,
            &mut w.mint,
            w.now,
            by,
            w.crew,
            part,
            w.ground,
            at,
            true,
            (up, 2_060_000),
            &|_| 280.into(),
        );
        got.unwrap_or_else(|r| panic!("its ground at {up}: {r:?}"));
    }
}

/// #9963: a part laid down leaves its crew's node at rest under it, said in the node that node is in: the open
/// ground, whether the crew works there, on a building's ground floor or on the floor above (`frame-mismatch` on
/// both floors, as it was: the node was said to be on the floor).
#[test]
fn i9963_a_part_laid_on_any_floor_leaves_its_crews_node_on_the_open_ground() {
    let open = sim::ground::scene::GROUND;
    let at = Vec3::new(5_000_000, 0, -1_000_000);
    // A floor's middle is 20.3 m east and 20 m south of the open ground's, and as high as is said.
    for up in [None, Some(0), Some(3_000_000)] {
        let stranger = Vec3::new(20_000_000, up.unwrap_or(0) + 500_000, 20_000_000);
        let mut w = PutWorld::resting(open, stranger, [1_000_000, 0], Rests::Floor);
        let (floor, under) = match up {
            None => (w.ground, at),
            Some(y) => (w.holders[0], Vec3::new(25_300_000, y, 19_000_000)),
        };
        let part = w.asm.held[&w.crew];
        let by = (w.mint.mint().expect("an id"), w.mint.mint().expect("an id"));
        let got = w.asm.settle(
            &mut w.tree,
            &w.acts,
            &mut w.mint,
            w.now,
            by,
            w.crew,
            part,
            floor,
            (at, Quat::IDENTITY),
            false,
            (0, 2_060_000),
            &|_| 280.into(),
        );
        got.unwrap_or_else(|r| panic!("a floor at {up:?}: {r:?}"));
        let is = |id: Id| {
            let node = w
                .tree
                .node(w.tree.handle(id).expect("there"))
                .expect("there");
            (node.parent(), node.place().expect("placed").position)
        };
        assert_eq!(is(part), (Some(floor), at), "a floor at {up:?}");
        assert_eq!(is(w.crew), (Some(w.ground), under), "a floor at {up:?}");
    }
}

/// Both carriers cut off, 906 mm out, their places 935 mm out: either steps to 955 mm when nothing is in its way.
const BOTH: (i64, [i64; 2]) = (1_870_000, [906_000, 906_000]);

/// Where a body stands in the way of the front's step (0) or the back's (1), and of nobody else's.
fn in_the_way_of(k: usize) -> Vec3 {
    Vec3::new(5_000_000 + [1, -1][k] * (955_000 + 300_000), 0, 0)
}

/// The put of [`BOTH`] in `w` is refused in exactly these words, naming carrier `k`, and nothing else happens. Its
/// next (#7579): set down, each carrier of `stuck` walks to where it would stand clear, and the crew takes again.
fn refused_naming(mut w: PutWorld, k: usize, stuck: &[usize]) {
    let (at, place) = [("5.906", "5.935"), ("4.094", "4.065")][k];
    let (body, part, crew) = (show(w.bodies[k]), show(w.asm.held[&w.crew]), show(w.crew));
    let walks: Vec<String> = stuck
        .iter()
        .map(|&j| {
            format!(
                "{} walk to {},0.000",
                show(w.bodies[j]),
                ["6.005", "3.995"][j]
            )
        })
        .collect();
    let said = format!(
        "{body} holds {part} and would stand where it goes (at {at},0.000 m; its place {place},0.000 m); next: \
         carry set-down {crew}, then {}, then part take {crew} {part}, then the same put",
        walks.join(", ")
    );
    let before = w.tree.to_state();
    let r = w.put(BOTH.0, BOTH.1).expect_err("refused");
    assert_eq!(
        (r.name, r.detail.as_str()),
        ("site.occupied", said.as_str())
    );
    assert_eq!(w.tree.to_state(), before, "nothing written");
    assert!(!w.asm.busy(w.crew), "nobody set moving");
}

/// #5612: with both carriers cut off and only the front unable to step, the refusal names the front. Main's put,
/// which steps nobody, names the first one cut off: the front too.
#[test]
fn a_put_names_the_front_when_only_the_front_cannot_step() {
    refused_naming(PutWorld::with(in_the_way_of(0)), 0, &[0]);
}

/// #5612: with both cut off and only the back unable to step, the refusal names the back. This is not main's text:
/// main names the front. Both refuse, with the same next, which moves nobody in either (#5616).
#[test]
fn a_put_names_the_back_when_only_the_back_cannot_step() {
    refused_naming(PutWorld::with(in_the_way_of(1)), 1, &[1]);
}

/// #5612: with both cut off and neither able to step, the refusal names the front, as main's does.
#[test]
fn a_put_names_the_front_when_neither_can_step() {
    let mut w = PutWorld::new();
    w.open = false;
    refused_naming(w, 0, &[0, 1]);
}

/// #5612: in each of the first two starts above, the one whose way is not blocked can step: cut off alone, the
/// other clear already, it does. With nobody in the way, both do.
#[test]
fn where_only_one_way_is_blocked_the_other_carrier_steps() {
    for (blocked, feet, want) in [
        (0, [960_000, 906_000], [960_000, 955_000]),
        (1, [906_000, 960_000], [955_000, 960_000]),
    ] {
        let mut w = PutWorld::with(in_the_way_of(blocked));
        let walks = w.put(BOTH.0, feet).expect("the other one steps");
        assert_eq!(
            w.ends(feet, &walks),
            want,
            "carrier {blocked}'s way blocked"
        );
    }
    let mut w = PutWorld::new();
    let walks = w.put(BOTH.0, BOTH.1).expect("both step");
    assert_eq!(w.ends(BOTH.1, &walks), [955_000, 955_000]);
}

/// #5612: a step is tried on the open ground only. On any other ground (a building's floor, a deck) the stuck put
/// keeps its answer, next and all, and nobody moves: a body just off that floor's edge would not be counted.
#[test]
fn a_step_is_taken_on_the_open_ground_only() {
    let far = Vec3::new(20_000_000, 0, 20_000_000);
    for kind in [sim::ground::scene::FLOOR, "test:ground"] {
        let mut w = PutWorld::on(kind, far, [1_000_000, 0]);
        refused_as_before(&mut w, kind);
    }
    let mut w = PutWorld::on(sim::ground::scene::GROUND, far, [1_000_000, 0]);
    let (span, feet, _) = STUCK;
    w.put(span, feet).expect("on the open ground");
}

/// #5612: a body the world's controller does not have (so how it stands, and how tall it is, cannot be read) stops
/// every step on its ground, however far off it is: never a guess. The put is refused as before. Known, the same
/// body stops nobody from there.
#[test]
fn a_body_that_cannot_be_read_stops_every_step_however_far_off() {
    let (span, feet, _) = STUCK;
    for at in [
        Vec3::new(900_000_000, 0, 900_000_000),
        Vec3::new(-900_000_000, 400_000_000, 0),
    ] {
        let mut w = PutWorld::with(at);
        w.put(span, feet).expect("known, it is in nobody's way");
        let mut w = PutWorld::with(at);
        w.stranger = w.bodies[0];
        refused_as_before(&mut w, "a body that cannot be read");
    }
}

/// #5612: a body on something on the crew's ground counts where it is on the ground's plan: one on a low porch
/// beside the step's end, and one on a deck 2.5 m over it, whom the step could not touch (what leaving no body out
/// for its height costs). In a slot (seated), its whole height and radius count from its node, whichever way it is
/// turned. Each is asked just clear, and a micrometre nearer.
#[test]
fn a_step_keeps_its_room_from_a_body_on_a_porch_a_deck_or_a_seat() {
    let (span, feet, out) = STUCK;
    let line = [1_000_000, 0];
    let world = |at: Vec3, rests| PutWorld::resting(sim::ground::scene::GROUND, at, line, rests);
    for (rests, y, room) in [
        (Rests::Floor, 150_000, 560_000),
        (Rests::Floor, 2_500_000, 560_000),
        (Rests::Slot, 450_000, 2_310_000),
    ] {
        let why = format!("{rests:?}, {y} µm up, {room} µm of room");
        let at = |out: i64| Vec3 {
            y,
            ..beyond(out, 0)
        };
        let mut w = world(at(room), rests);
        let walks = w.put(span, feet).unwrap_or_else(|r| panic!("{why}: {r:?}"));
        assert_eq!(w.ends(feet, &walks), [out, feet[1]], "{why}: just clear");
        // #7187: a micrometre nearer, its line turned keeps the room.
        turned_clear_of(&mut world(at(room - 1), rests), at(room - 1), room, &why);
    }
}

/// #9097: a body nothing says the place of (in a slot whose point neither its holder nor its entry states) is left
/// out of the bodies round a put, as the follower guard leaves it out: where it is is not known, so it is in
/// nobody's way. Before, one such body stopped every step of every crew on its ground (#5612 read it so), however
/// far off its holder. Right by the crew, the put takes the plain step, as with nobody there.
#[test]
fn i9097_a_body_that_cannot_be_placed_stops_no_step() {
    let (span, feet, _) = STUCK;
    let line = [1_000_000, 0];
    let far = Vec3::new(900_000_000, 0, 900_000_000);
    let world = |at, rests| PutWorld::resting(sim::ground::scene::GROUND, at, line, rests);
    let plain = world(far, Rests::Ground);
    let mut clear = plain;
    let ends = {
        let walks = clear.put(span, feet).expect("nobody near");
        clear.ends(feet, &walks)
    };
    for at in [
        far,
        Vec3 {
            y: 450_000,
            ..beyond(2_310_000 - 1, 0)
        },
    ] {
        let mut w = world(at, Rests::SeatOfNoPoint);
        let walks = w
            .put(span, feet)
            .unwrap_or_else(|r| panic!("a body with no place, at {at:?}, stops nobody: {r:?}"));
        assert_eq!(w.ends(feet, &walks), ends, "the plain step, at {at:?}");
    }
}

/// #8844: a body seated in a place its thing lists no point for, whose entry gives one (a stage's, a bench's: the
/// places of 85 shipped kinds), is where that point has it: far off it stops nobody (on main it stopped every step
/// of every crew on its ground), and near it keeps the room a seated body keeps, a micrometre nearer turned.
#[test]
fn i8844_a_body_in_a_place_its_entry_gives_counts_there() {
    let (span, feet, out) = STUCK;
    let line = [1_000_000, 0];
    let given = Some(Vec3::new(-300_000, 500_000, 0));
    let world = |at: Vec3| {
        let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, line, Rests::SeatOfNoPoint);
        w.given = given;
        w
    };
    world(Vec3::new(900_000_000, 0, 900_000_000))
        .put(span, feet)
        .expect("placed by its entry, it is in nobody's way");
    let room = 2_310_000;
    let at = |out: i64| Vec3 {
        y: 450_000,
        ..beyond(out, 0)
    };
    let mut w = world(at(room));
    let walks = w.put(span, feet).expect("just clear");
    assert_eq!(w.ends(feet, &walks), [out, feet[1]], "just clear");
    let mut near = world(at(room - 1));
    turned_clear_of(
        &mut near,
        at(room - 1),
        room,
        "a place whose entry gives its point",
    );
}

/// #8844 review: a body on a thing away on its own course (a balloon aloft) is left out of the bodies round a put:
/// placed where the tree has the thing, right by the crew, it would hold up the step; read as not known, every step
/// of every crew on its ground. It stops neither: the put takes the plain step, as with nobody there.
#[test]
fn i8844_a_rider_aloft_stops_no_crew() {
    let (span, feet, _) = STUCK;
    let line = [1_000_000, 0];
    let at = Vec3 {
        y: 450_000,
        ..beyond(2_310_000 - 1, 0)
    };
    let mut w = PutWorld::resting(sim::ground::scene::GROUND, at, line, Rests::Aloft);
    let walks = w.put(span, feet).expect("a rider aloft is in nobody's way");
    let mut clear = PutWorld::resting(
        sim::ground::scene::GROUND,
        Vec3::new(900_000_000, 0, 900_000_000),
        line,
        Rests::Ground,
    );
    let plain = clear.put(span, feet).expect("nobody near");
    assert_eq!(
        w.ends(feet, &walks),
        clear.ends(feet, &plain),
        "the plain step"
    );
}

/// #5612: a moving body counts where its last sample has carried it by the put, not where the sample was: one
/// coming nearer keeps the step off its own line where it would stand too near by then (#7187: the line turned is
/// taken), and one going away lets the step through on it. After
/// 1 s its sample carries it no further. Where it goes after the put is asked is not looked at.
#[test]
fn a_moving_body_counts_where_its_last_sample_has_carried_it() {
    let (span, feet, out) = STUCK;
    let line = [1_000_000, 0];
    let world = |from: i64, speed: i64, now: Micros| {
        let rests = Rests::Moving(speed);
        let mut w = PutWorld::resting(sim::ground::scene::GROUND, beyond(from, 0), line, rests);
        w.now = now;
        w
    };
    // Half a second on: 1 m/s nearer, 1 m/s away. Three seconds on: 1 m, not 3 m.
    for (from, speed, now) in [
        (1_060_000, -1_000_000, 500_000),
        (60_000, 1_000_000, 500_000),
        (1_560_000, -1_000_000, 3_000_000),
    ] {
        let why = format!("from {from} µm beyond, {speed} µm/s, {now} µs on");
        let mut w = world(from, speed, now);
        let walks = w.put(span, feet).unwrap_or_else(|r| panic!("{why}: {r:?}"));
        assert_eq!(w.ends(feet, &walks), [out, feet[1]], "{why}: just clear");
        // #7187: a micrometre nearer, its line turned keeps the room from where the body is carried to by then.
        let carried = from - 1 + speed * now.min(1_000_000) / 1_000_000;
        turned_clear_of(
            &mut world(from - 1, speed, now),
            beyond(carried, 0),
            560_000,
            &why,
        );
    }
}

/// #7584: the end of a raise judges a body where the part goes by its own size class, as the walkers' map cuts round
/// it. The frame stood up 5 m east, a body not of the crew 240 mm off a post's face: inside a standard body's
/// radius (280 mm), clear of a small one's (200 mm). Of the small class it refuses nothing and the frame is seated;
/// of the standard class it is `site.occupied`, nothing written.
#[test]
fn a_raises_end_judges_a_body_where_the_part_goes_by_its_own_class() {
    use replica::kinds::sizes::Size;
    let at = Vec3::new(5_000_000, 0, 0);
    let turn = PutWorld::new().turn;
    let off_post = turn
        .rotate(Vec3::new(572_000, 0, 38_000 + 240_000))
        .expect("a point");
    let stranger = Vec3::new(at.x + off_post.x, 0, at.z + off_post.z);
    for size in [Size::Small, Size::Standard] {
        let mut w = PutWorld::with(stranger);
        let part = w.asm.held[&w.crew];
        let by = (w.mint.mint().expect("an id"), w.mint.mint().expect("an id"));
        let before = w.tree.to_state();
        let s = w.stranger;
        let radius = |b: Id| -> Room {
            if b == s {
                size.radius_mm().into()
            } else {
                Size::Standard.radius_mm().into()
            }
        };
        let got = w.asm.settle(
            &mut w.tree,
            &w.acts,
            &mut w.mint,
            w.now,
            by,
            w.crew,
            part,
            w.ground,
            (at, turn),
            true,
            (0, 2_060_000),
            &radius,
        );
        match size {
            Size::Small => got.expect("a small body 240 mm off the post refuses nothing"),
            _ => {
                let r = got.expect_err("a standard body 240 mm off the post");
                assert_eq!(r.name, "site.occupied", "{r:?}");
                assert!(r.detail.contains(&show(s)), "names it: {}", r.detail);
                assert_eq!(w.tree.to_state(), before, "nothing written");
            }
        }
    }
}

/// #5612: two carriers walking at once keep two radii apart at every moment, not only where they end; ones that
/// start nearer never come nearer; ones that start farther may come nearer, down to it; they always end so.
#[test]
fn carriers_walking_at_once_keep_their_room_at_every_moment() {
    let p = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
    // Two standard bodies' radii.
    let room = i128::from(2 * sim::ground::HUMAN_RADIUS * 1000);
    assert_eq!(room, 560_000);
    let ok = |a, b, why: &str| assert!(keep_apart(a, b, room), "{why}");
    let not = |a, b, why: &str| assert!(!keep_apart(a, b, room), "{why}");
    let stays = |q: Vec3| (q, q);
    ok((p(906, 0), p(955, 0)), (p(-946, 0), p(-955, 0)), "both out");
    // A side beside the line, and steps of two lengths.
    ok((p(0, 450), p(0, 550)), stays(p(0, -450)), "a side out");
    ok(
        (p(0, 0), p(100, 0)),
        (p(700, 0), p(670, 0)),
        "nearer, 570 mm",
    );
    not((p(0, 0), p(100, 0)), (p(700, 0), p(650, 0)), "to 550 mm");
    // Crossing: apart at both ends, through each other midway.
    not((p(0, 0), p(1_000, 0)), (p(1_000, 1), p(0, 1)), "through");
    // Two who cross the same point at different times never meet.
    ok(
        (p(0, 0), p(1_000, 0)),
        (p(1_000, 700), p(2_000, 0)),
        "in turn",
    );
    // Starting 400 mm apart: never nearer, and two radii apart in the end.
    not((p(0, 0), p(0, 100)), stays(p(0, -400)), "ends 500 mm apart");
    ok((p(0, 0), p(0, 160)), stays(p(0, -400)), "ends 560 mm apart");
    not((p(0, 0), p(0, -1_000)), stays(p(0, -400)), "past it");
}

/// #5612: a walk through a box at a body's height is not clear, however thin the box and wherever on the walk it
/// is; one a body walks under, or steps over, is.
#[test]
fn a_walk_is_clear_of_boxes_at_a_bodys_height_only() {
    let thin = |x: i64, lo: i64, hi: i64| {
        let x = x * 1000;
        let q = [
            [x, -900_000],
            [x + 2_000, -900_000],
            [x + 2_000, 900_000],
            [x, 900_000],
        ];
        Fixed::with_heights(vec![q], vec![[lo * 1000, hi * 1000]])
    };
    let walk = |f: &Fixed| {
        walk_clear(
            f,
            Vec3::ZERO,
            Vec3::new(100_000, 0, 0),
            sim::ground::HUMAN_RADIUS,
        )
    };
    assert!(!walk(&thin(50, 700, 760)), "a rail across it, 0.7 m up");
    assert!(!walk(&thin(379, 700, 760)), "within a body's radius");
    assert!(walk(&thin(400, 700, 760)), "beyond it");
    assert!(walk(&thin(50, 1_800, 1_900)), "high enough to walk under");
    assert!(!walk(&thin(50, 1_799, 1_900)), "a millimetre too low");
    assert!(walk(&thin(50, 0, 220)), "low enough to step over");
    assert!(!walk(&thin(50, 0, 221)), "a millimetre too high");
    for x in -270..=370 {
        assert!(!walk(&thin(x, 700, 760)), "no gap at {x} mm");
    }
    // Every point the ground is asked at is at most 5 mm from the next, both ends included.
    let (a, b) = (Vec3::new(3, 0, 5), Vec3::new(-61_234, 0, 97_531));
    let points = along(a, b, GROUND_STEP);
    assert_eq!((points[0], points[points.len() - 1]), (a, b));
    for w in points.windows(2) {
        assert!(on_plan(w[0], w[1]) <= i128::from(GROUND_STEP), "{w:?}");
    }
}

/// #5612: what is admitted with no step is answered exactly as before: one clear of the cut stands where it is, and
/// one inside it whose place is clear is walked to that place, no further.
#[test]
fn a_put_whose_places_are_clear_of_the_cut_moves_its_carriers_as_before() {
    let cases = [
        (1_960_000, [980_000, 980_000], [980_000, 980_000]),
        (1_870_000, [952_100, 960_000], [952_100, 960_000]),
        (1_960_000, [980_000, 700_000], [980_000, 980_000]),
        (1_904_002, [940_000, 960_000], [952_001, 960_000]),
    ];
    for (span, feet, want) in cases {
        let mut w = PutWorld::new();
        let walks = w.put(span, feet).expect("admitted");
        assert_eq!(w.ends(feet, &walks), want, "span {span}: {walks:?}");
        let walked = (0..2).filter(|k| feet[*k] != want[*k]).count();
        assert_eq!(walks.len(), walked, "nobody else walks: {walks:?}");
    }
}
#[test]
fn both_contact_points_must_be_in_reach_even_when_the_middle_is() {
    let body = Id::new(replica::ids::Scope([1; 16]), 5).unwrap();
    let mut c = Carrier {
        body,
        feet: Vec3::ZERO,
        more: 0,
        reach: 2_060_000,
        grip: Vec3::new(650_000, 1_900_000, 0),
        hands: None,
    };
    let node = (Vec3::ZERO, Quat::IDENTITY);
    assert!(out_of_reach(&[c], node).is_ok());
    // The first pose is exactly at reach. The second is outside it
    // by less than a micrometre and must agree with a stationary step.
    for z in [0, 1_000] {
        c.hands = Some([
            Vec3::new(600_000, 1_900_000, 0),
            Vec3::new(GRIP_REACH, 1_900_000, z),
        ]);
        assert_eq!(out_of_reach(&[c], node).is_ok(), z == 0);
    }
    c.hands = Some([
        Vec3::new(550_000, 1_900_000, 0),
        Vec3::new(750_000, 1_900_000, 0),
    ]);
    assert_eq!(
        out_of_reach(&[c], node).unwrap_err().name,
        "part.grip-out-of-reach"
    );
    c.hands = Some([
        Vec3::new(650_000, 1_800_000, 0),
        Vec3::new(650_000, 2_060_001, 0),
    ]);
    assert_eq!(
        out_of_reach(&[c], node).unwrap_err().name,
        "part.grip-out-of-reach"
    );
}

/// A translated walker reaches both ends of this two-leg feed, but its early arrival
/// loses the far hand near the slide's end. Admission must judge the executed walk.
#[test]
fn a_fed_walker_keeps_both_contacts_through_its_native_track() {
    fed_walker_track(Quat::new(551_450_921, 0, -921_316_116, 0).unwrap(), false);
    // The same generic pair of carriers and clear ground admits the slide without
    // that turn. Refusing the unsafe proposal must not prohibit ordinary feeds.
    fed_walker_track(Quat::new(533_995_715, 0, -931_541_776, 0).unwrap(), true);
}

fn fed_walker_track(end_turn: Quat, safe: bool) {
    use replica::effects::fixture_bytes;
    use replica::encode::{Value, decode};
    use sim::controller::{Controller, Track};

    let id = |n| Id::new(replica::ids::Scope([0x61; 16]), n).unwrap();
    let ground = id(1);
    let held = Quat::new(551_450_921, 0, 921_316_116, 0).unwrap();
    let from = (
        Vec3::new(0, 1_050_000, 0),
        Quat::new(533_995_715, 0, -931_541_776, 0).unwrap(),
    );
    let to = (Vec3::new(-1_153_168, 500_000, 24_269), end_turn);
    let crew = [
        (id(2), -488_832, 834_730, 1),
        (id(3), 488_832, -834_731, -1),
    ]
    .map(|(body, x, z, side)| {
        let hands =
            [1_097_000, 1_297_000].map(|z| held.rotate(Vec3::new(0, 51_000, side * z)).unwrap());
        Carrier {
            body,
            feet: Vec3::new(x, 0, z),
            more: 0,
            reach: 2_060_000,
            grip: held.rotate(Vec3::new(0, 51_000, side * 1_197_000)).unwrap(),
            hands: Some(hands),
        }
    });
    let feed = Feed {
        load: None,
        most: 2_000_000,
        half_length: 1_397_000,
        place: 1_697_000,
        clear: &|_: &(), _, _| Ok(()),
        straight: &|_, _, _| Ok(()),
        planned: &|_, _, _, _| None,
        meets: &|_, _, _| false,
        bears: &|_: &(), _| true,
        walk: &|_: &(), _, _, _| true,
        radius: &|_| sim::ground::HUMAN_RADIUS,
        apart: &[],
        grips: &[],
        over: &|_, _| None,
        into: &|_, _, _| false,
        reads: &|_| UNREAD,
    };
    let admitted = fed(&(), &crew, from, to, &feed);
    // Execute the original candidate even when admission refuses it: this checks
    // the refusal against the native controller, not another reach predictor.
    let (rise, slide) = (1_400_000, 2_900_000);
    let via = (Vec3::new(0, 500_000, 0), from.1);
    let walks = crew.map(|c| {
        let to = Vec3::new(c.feet.x + to.0.x, 0, c.feet.z + to.0.z);
        Walk {
            body: c.body,
            from: c.feet,
            to,
            speed: pace(c.feet, to, slide),
        }
    });
    if let Ok(f) = &admitted {
        assert_eq!((f.rise, f.slide), (rise, slide));
        assert_eq!(f.walks.len(), 2);
    }
    let Value::Array(families) = decode(
        &fixture_bytes(include_str!(
            "../../../replica/fixtures/bodies/families.diag"
        ))
        .unwrap(),
    )
    .unwrap()
    .value
    else {
        panic!("body families")
    };
    let family = families
        .iter()
        .map(|v| replica::bodies::Family::from_value(v).unwrap())
        .find(|f| {
            f.resources
                .iter()
                .any(|r| r.class == replica::bodies::Class::Manipulator)
        })
        .unwrap();
    let corners = vec![
        [-10_000, 0, -10_000],
        [10_000, 0, -10_000],
        [10_000, 0, 10_000],
        [-10_000, 0, 10_000],
    ];
    let surface = sim::mover::Surface::new(
        ground,
        vec![sim::ground::Piece {
            outline: vec![corners.clone()],
            vertices: corners,
            triangles: vec![[0, 2, 1], [0, 3, 2]],
            ground: sim::gaits::Ground::Dry,
        }],
    );
    let mut controller = Controller::new();
    for c in &crew {
        let body = surface
            .place(
                c.body,
                Frame {
                    node: ground,
                    slot: None,
                },
                c.feet,
                Quat::IDENTITY,
            )
            .unwrap();
        controller.add(family.clone(), body).unwrap();
    }
    let surfaces = BTreeMap::from([(ground, surface)]);
    let tick = sim::activity::carry::HOIST_TICK;
    for k in 0..=rise / tick {
        out_of_reach(&crew, between(from, via, (0, rise), k * tick).unwrap()).unwrap();
    }
    let mut previews = BTreeMap::new();
    for w in &walks {
        let track = Track {
            link: None,
            line: vec![w.to],
            speed: w.speed,
            to: ground,
            arrive: None,
            hold: false,
        };
        previews.insert(w.body, (track.clone(), w.from));
        controller.carry(w.body, track).unwrap();
    }
    let mut first_bad = None;
    for k in 1..=slide / tick {
        let stepped = controller.step(&surfaces, tick, rise + k * tick);
        assert!(stepped.refused.is_empty(), "{:?}", stepped.refused);
        let contacts = crew.map(|c| Carrier {
            feet: controller.body(c.body).unwrap().pose.position,
            ..c
        });
        for c in &contacts {
            let (preview, feet) = previews.get_mut(&c.body).unwrap();
            *feet = preview.step_position(*feet, tick).unwrap();
            assert_eq!(*feet, c.feet, "native track preview at tick {k}");
            assert!(
                matches!(controller.body(c.body).unwrap().pose.support, Support::Surface { surface, height: 0 } if surface == ground)
            );
        }
        let node = between(via, to, (0, slide), k * tick).unwrap();
        if out_of_reach(&contacts, node).is_err() {
            first_bad.get_or_insert(k);
        }
    }
    if safe {
        assert_eq!(first_bad, None);
        admitted.expect("the safe native walk remains admitted");
    } else {
        assert_eq!(first_bad, Some(56));
        assert_eq!(
            admitted
                .expect_err("unsafe native walk refused before either leg")
                .name,
            "part.grip-out-of-reach"
        );
    }
}

/// Racks first, never racks only (#7755): the timber rail, a shade's part, authors its pair of hands along it, 50 mm
/// either side of each grip. Its crew at its own places reaches both hands; a front stepped back until its hold's
/// middle is 680 mm off is refused by name for its farther hand, 730 mm off, though its middle alone would pass.
#[test]
fn a_timber_rails_authored_pair_is_reached_hand_by_hand() {
    let e = replica::rules::json::parse(include_str!(
        "../../../../../content/kinds/carpentry/timber_rail.json"
    ))
    .unwrap();
    let load = Load::of(&e).unwrap();
    let g = grips::grips_of(&e).unwrap();
    let id = |n| Id::new(replica::ids::Scope([0x72; 16]), n).unwrap();
    let held = load.held().unwrap();
    let [back, front] = load.places();
    let stood = |n, x| Stood {
        body: id(n),
        feet: Vec3::new(x, 0, 0),
        more: 0,
        reach: 2_060_000,
    };
    let carriers = |front_at| {
        Crew {
            grips: &g,
            load: &load,
            front: stood(1, front_at),
            back: stood(2, back),
            sides: &[],
        }
        .carriers(held)
        .unwrap()
    };
    let node = (Vec3::ZERO, Quat::IDENTITY);
    let placed = carriers(front);
    assert!(placed.iter().all(|c| c.hands.is_some()), "authored pairs");
    assert_eq!(out_of_reach(&placed, node), Ok(()));
    let hold = placed.iter().find(|c| c.body == id(1)).unwrap().grip;
    let back_off = carriers(hold.x + 680_000);
    let r = out_of_reach(&back_off, node).expect_err("its farther hand");
    assert_eq!(r.name, "part.grip-out-of-reach");
    assert!(
        r.detail.contains(&show(id(1))) && r.detail.contains("730 mm"),
        "{}",
        r.detail
    );
    let middles: Vec<Carrier> = back_off
        .iter()
        .map(|c| Carrier { hands: None, ..*c })
        .collect();
    assert_eq!(
        out_of_reach(&middles, node),
        Ok(()),
        "its middle alone passes"
    );
}

/// Where a refusal says the crew's node would be admitted ([`ADMITTED_AT`] x= z= mm), µm.
fn advised(r: &Refusal) -> Vec3 {
    let (_, at) = r.detail.split_once(ADMITTED_AT).expect("an advised place");
    let n = |k: &str| -> i64 {
        let v = at.split_once(k).expect("a coordinate").1;
        let v: String = v
            .chars()
            .take_while(|c| *c == '-' || c.is_ascii_digit())
            .collect();
        v.parse::<i64>().expect("mm") * 1000
    };
    Vec3::new(n("x="), 0, n("z="))
}

#[test]
fn a_put_approach_keeps_distance_admitted_after_the_observed_arrival_error() {
    let mut w = PutWorld::new();
    let target = Vec3::new(10_000_000, 0, 0);
    let r = w.put_at(1_870_000, [960_000, 960_000], target).unwrap_err();
    assert_eq!(r.name, "part.out-of-reach");
    let p = advised(&r);
    // The joined part stopped 4.402 mm outward and 0.701 mm across its offered station.
    // Mirror its approach side here; the unchanged Put distance must still admit it.
    let arrived = Vec3::new(p.x - 4_402, p.y, p.z + 701);
    assert!(
        i128::from(arrived.x - target.x).pow(2) + i128::from(arrived.z - target.z).pow(2)
            <= i128::from(PUT_REACH).pow(2),
        "the offered approach must not strand a normally arrived crew at the Put boundary"
    );
}

/// What a search of the tests below reads: nothing that changes.
const UNREAD: Reads = Reads {
    fixed: None,
    ground: 0,
    carriers: Vec::new(),
};

/// A crew's search on the plan (#9186): its carriers 0.9 m either side of its node, 3 m from its place, over ground
/// where nobody stands nearer that place than `shut` µm (`i64::MAX`: nowhere, so there is no answer).
struct Hunt {
    carriers: Vec<Carrier>,
    from: (Vec3, Quat),
    end: (Vec3, Quat),
    shut: i64,
    /// What stands between, from one x to another across the whole ground, and whether the crew comes round it.
    between: Option<([i64; 2], bool)>,
}

impl Hunt {
    fn new(shut: i64) -> Hunt {
        let scope = replica::ids::Scope([0x73; 16]);
        let feet = |x| Vec3::new(x, 0, 0);
        let carriers = [(1, 900_000), (2, -900_000)]
            .map(|(n, x)| Carrier {
                body: Id::new(scope, n).unwrap(),
                feet: feet(x),
                more: 0,
                reach: 2_060_000,
                grip: Vec3::new(x, 0, 0),
                hands: None,
            })
            .to_vec();
        Hunt {
            carriers,
            from: (Vec3::ZERO, Quat::IDENTITY),
            end: (feet(3_000_000), Quat::IDENTITY),
            shut,
            between: None,
        }
    }

    fn walkable(&self, _: Id, a: Vec3, to: Vec3) -> bool {
        if let Some(([w, e], _)) = self.between {
            return a.x.max(to.x) <= w || a.x.min(to.x) >= e;
        }
        self.shut != i64::MAX && dist(to, self.end.0) >= self.shut
    }

    fn ends(&self) -> [Id; 2] {
        [self.carriers[0].body, self.carriers[1].body]
    }

    /// The search in one go, with how many places it tries.
    fn whole(&self) -> (Option<Vec3>, usize) {
        let walkable = |b, p, q| self.walkable(b, p, q);
        let (ends, from, to) = (self.ends(), self.from, self.end);
        let yes = (&|_, _| true, &|_| true);
        let found = admitted_clear_from(&self.carriers, ends, from, to, &walkable, yes.0, yes.1);
        let spots = admission_spots(&self.carriers, from, to.0);
        let tried = found.map_or(spots.len(), |f| {
            1 + spots.iter().position(|p| *p == [f.x, f.z]).unwrap()
        });
        (found, tried)
    }

    /// One tick of it for `crew` when it is its turn at `now`, its tries added to `tried`; its ground at `version`.
    fn tick(
        &self,
        asm: &mut Assembly,
        crew: Id,
        now: Micros,
        version: u64,
        tried: &std::cell::Cell<usize>,
    ) -> Option<Option<Vec3>> {
        let walkable = |b, p, q| self.walkable(b, p, q);
        let yes = |_, _| true;
        let (ends, from, end) = (self.ends(), self.from, self.end);
        if asm.waits_turn(crew, (crew, Some(1)), from.0, &self.carriers, now) {
            return None;
        }
        let sought = Sought {
            part: crew,
            goal: (crew, Some(1)),
            from,
            end,
            ends,
            carriers: self.carriers.clone(),
            stood: self.carriers.clone(),
        };
        let try_at = |p, round: bool, t: &Tried| {
            tried.set(tried.get() + 1);
            let crew = &self.carriers;
            let start = |at| match round {
                true => round_from(end.0, at),
                false => Some(from.0),
            };
            let coming: Coming = (&start, &|_, _| true);
            let at = admitted_at(
                crew, ends, from, end, &walkable, &yes, coming, p, &t.refused,
            )?;
            start(at).filter(|_| round).or(Some(at))
        };
        let reads = || {
            Some(Reads {
                ground: version,
                ..UNREAD
            })
        };
        let rounds = || self.between.is_some_and(|(_, round)| round);
        let (searches, turns) = (&mut asm.searches, &mut asm.turns);
        let tries = Tries {
            pair_waiting: false,
            first_cost: 1,
            current: None,
            spots: &near_spots,
            rounds: &rounds,
            leave: 0,
        };
        let asks = (&tries, &try_at as &TryAt);
        let found = Assembly::look(searches, turns, (crew, now), sought, &reads, asks);
        asm.put_ended(crew, Some(found.map_or(SEARCHING, |_| "part.out-of-reach")));
        found
    }
}

/// The same outline and route can give a different answer. Compare a
/// finished search with a new one in both directions for each change.
#[test]
fn i9342_changed_hands_bearing_and_obstacles_are_checked_afresh() {
    use crate::held_way::Grip;
    use sim::activity::carry::{node_bears, outline_at};
    let w = PutWorld::new();
    let hunt = Hunt::new(0);
    let at = (Vec3::ZERO, w.load.turn);
    let (ring, band) = outline_at(&w.load, at, 0).unwrap();
    let supported = Fixed::with_heights(vec![ring], vec![[band[0] - 100_000, band[0]]]);
    let lower = Fixed::with_heights(vec![ring], vec![[band[0] - 200_000, band[0] - 100_000]]);
    assert!(node_bears(&supported, &w.load, 0, at).unwrap());
    assert!(!node_bears(&lower, &w.load, 0, at).unwrap());
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Change {
        Ready,
        Fixed,
        TwoHands,
        GripMoved,
        Lower,
        NewGoal,
    }
    let run = |asm: &mut Assembly, k: i64, change| {
        let mut load = w.load;
        if change == Change::GripMoved {
            load.grips[1] -= 10_000;
            assert_eq!(outline_at(&load, at, 0).unwrap(), (ring, band));
        }
        let fx = if change == Change::Lower {
            &lower
        } else {
            &supported
        };
        let things = vec![AtRest {
            id: w.stranger,
            loose: change != Change::Fixed,
            boxes: Fixed::new(vec![[
                [-100_000, -100_000],
                [100_000, -100_000],
                [100_000, 100_000],
                [-100_000, 100_000],
            ]]),
        }];
        let record = search::Recording::default();
        let world = search::World {
            record: &record,
            load,
            floor: 0,
            sizes: &|_| (None, false),
            surface: &|_| None,
            fixed: &|_| Some(fx),
            installed: &|_| None,
        };
        let current = search::Current {
            world: &world,
            tree: &w.tree,
            things: &|| &things,
            site_boxes: &|| None,
            request: search::Request {
                ground: w.ground,
                parent: None,
                rests: true,
                joins: vec![],
                members: vec![],
                grips: vec![Grip {
                    at: Vec3::ZERO,
                    hands: None,
                    needs: if change == Change::TwoHands { 2 } else { 1 },
                    by: vec![],
                }],
                apart: vec![],
                load,
                floor: 0,
                sizes: vec![],
                kinds: ("part".into(), "goal".into()),
                frames: [None; 2],
                placement: hunt.end,
            },
        };
        let slot = if change == Change::NewGoal { 2 } else { 1 };
        let sought = Sought {
            part: w.crew,
            goal: (w.crew, Some(slot)),
            from: hunt.from,
            end: hunt.end,
            ends: hunt.ends(),
            carriers: hunt.carriers.clone(),
            stood: hunt.carriers.clone(),
        };
        let feed = Feed::out(
            &load,
            &|_, _, _| Ok(()),
            &|_, _| true,
            &|_, _, _, _| true,
            &|_| 280,
        );
        let point = Vec3::ZERO;
        let tries = std::cell::Cell::new(0);
        let action = |_: [i64; 2], _: bool, _: &Tried| {
            tries.set(1 + tries.get());
            record.obstacle(&Unfed::Walk(w.bodies[0], point, point), &feed);
            let blocker = feed_block(&w.tree, w.ground, &things, &|f| {
                !walk_clear(f, point, point, 280)
            });
            record.load(&load, 0, at, None);
            let bears = node_bears(fx, &load, 0, at).unwrap();
            // One spare hand, and the original end hold.
            (blocker == Some(FeedBlock::Free)
                && slot == 1
                && bears
                && current.request.grips[0].needs <= 1
                && load.grips[1] == w.load.grips[1])
                .then_some(point)
        };
        let asks = Tries {
            pair_waiting: false,
            first_cost: 1,
            current: Some(&current),
            spots: &|_| vec![[0, 0]],
            rounds: &|| false,
            leave: 0,
        };
        let result = Assembly::look(
            &mut asm.feeds,
            &mut asm.turns,
            (w.crew, k * 50_000),
            sought,
            &|| None,
            (&asks, &action),
        );
        (result, tries.get())
    };
    for change in [
        Change::Fixed,
        Change::TwoHands,
        Change::GripMoved,
        Change::Lower,
        Change::NewGoal,
    ] {
        let mut saved = PutWorld::new().asm;
        for (tick, state) in [(1, change), (2, change), (3, Change::Ready), (4, change)] {
            let (fresh, _) = run(&mut PutWorld::new().asm, tick, state);
            assert_eq!(fresh, Some((state == Change::Ready).then_some(Vec3::ZERO)));
            let (answer, calls) = run(&mut saved, tick, state);
            assert_eq!(answer, fresh, "{change:?} at {tick}");
            // Only the repeated, unchanged refusal may avoid the check.
            assert_eq!(calls, i32::from(tick != 2), "{change:?} at {tick}");
        }
    }
}

/// With 25 places, the ordinary one- and two-pass searches leave 11
/// and 10 tries. Both must fit a deferred pair on the finishing turn.
#[test]
fn i9384_a_short_finish_saves_one_place_without_taking_another_crews_turn() {
    let w = PutWorld::new();
    let hunt = Hunt::new(0);
    let sought = Sought {
        part: w.crew,
        goal: (w.crew, Some(1)),
        from: hunt.from,
        end: hunt.end,
        ends: hunt.ends(),
        carriers: hunt.carriers.clone(),
        stood: hunt.carriers.clone(),
    };
    for (round, late, waiting, finish, left) in [
        (false, false, false, 2, 11),
        (true, false, false, 4, 10),
        (false, false, true, 4, 23),
        (true, false, true, 5, 22),
        (false, true, true, 4, 23),
    ] {
        let mut asm = PutWorld::new().asm;
        let asks = Tries {
            pair_waiting: waiting,
            first_cost: 1,
            current: None,
            spots: &|_| (0..25).map(|x| [x, 0]).collect(),
            rounds: &|| round,
            leave: 0,
        };
        let count = std::cell::Cell::new(0);
        let action = |[x, _]: [i64; 2], second: bool, _: &Tried| {
            assert_eq!(x + if second { 25 } else { 0 }, count.get());
            count.set(count.get() + 1);
            (late && x == 24).then_some(hunt.end.0)
        };
        for tick in 1..=finish + 1 {
            let now = tick * 50_000;
            if tick == 3 && finish > 2 {
                assert!(asm.turns.take(w.stranger, now));
                asm.turns.answered(w.stranger);
            }
            let result = Assembly::look(
                &mut asm.searches,
                &mut asm.turns,
                (w.crew, now),
                sought.clone(),
                &|| None,
                (&asks, &action),
            );
            assert_eq!(
                result,
                (tick >= finish).then_some(late.then_some(hunt.end.0))
            );
            if tick == finish {
                assert_eq!(asm.turns.left, left);
            }
        }
        assert_eq!(count.get(), if round { 50 } else { 25 });
    }
}

/// #9384. Only A is in the cursor. An opposite result B must be
/// checked again through A, even after a short turn or a lost turn.
#[test]
fn i9384_both_feeds_are_charged_and_rechecked_from_the_first_start() {
    let w = PutWorld::new();
    let hunt = Hunt::new(0);
    let (a, b) = (hunt.from.0, hunt.end.0);
    assert_ne!(a, b);
    let run = |asm: &mut Assembly, tick: i64, here: bool, other: bool| {
        let record = search::Recording::default();
        let world = search::World {
            record: &record,
            load: w.load,
            floor: 0,
            sizes: &|_| (None, false),
            surface: &|_| None,
            fixed: &|_| None,
            installed: &|_| None,
        };
        let things = vec![];
        let current = search::Current {
            world: &world,
            tree: &w.tree,
            site_boxes: &|| Some(vec![]),
            things: &|| &things,
            request: search::Request {
                ground: w.ground,
                parent: Some(w.crew),
                rests: true,
                joins: vec![],
                members: vec![],
                grips: vec![],
                apart: vec![],
                load: w.load,
                floor: 0,
                sizes: vec![],
                kinds: ("part".into(), "goal".into()),
                frames: [None; 2],
                placement: hunt.end,
            },
        };
        let sought = Sought {
            part: w.crew,
            goal: (w.crew, Some(1)),
            from: hunt.from,
            end: hunt.end,
            ends: hunt.ends(),
            carriers: hunt.carriers.clone(),
            stood: hunt.carriers.clone(),
        };
        let asks = Tries {
            pair_waiting: false,
            first_cost: FEED_JUDGED + 1,
            current: Some(&current),
            spots: &|_| vec![[a.x, a.z]],
            rounds: &|| false,
            leave: 0,
        };
        let calls = std::cell::Cell::new(0);
        let action = |spot, round, t: &Tried| {
            assert_eq!((spot, round), ([a.x, a.z], false));
            calls.set(calls.get() + 1);
            t.more.set(FEED_JUDGED);
            Some(if here {
                a
            } else {
                t.opposite(a, || {
                    calls.set(calls.get() + 1);
                    other.then_some(b)
                })
            })
        };
        let result = Assembly::look(
            &mut asm.feeds,
            &mut asm.turns,
            (w.crew, tick * 50_000),
            sought,
            &|| None,
            (&asks, &action),
        );
        (result, calls.get(), asm.turns.left)
    };
    let mut asm = PutWorld::new().asm;
    assert_eq!(run(&mut asm, 1, false, true), (None, 1, 4));
    assert_eq!(asm.feeds[&w.crew].next, 0);
    assert!(asm.turns.take(w.stranger, 100_000));
    assert_eq!(run(&mut asm, 2, false, true), (None, 0, 24));
    asm.turns.answered(w.stranger);
    assert_eq!(run(&mut asm, 3, false, true), (Some(Some(b)), 2, 8));
    assert_eq!(run(&mut asm, 4, false, true), (Some(Some(b)), 2, 8));
    assert!(asm.turns.take(w.crew, 250_000));
    asm.turns.left = 12;
    assert_eq!(run(&mut asm, 5, false, true), (None, 1, 4));
    assert_eq!(asm.feeds[&w.crew].next, 0);
    assert_eq!(run(&mut asm, 6, true, true), (Some(Some(a)), 1, 16));
    for opened in [true, false] {
        let mut changed = PutWorld::new().asm;
        assert!(changed.turns.take(w.crew, 50_000));
        changed.turns.left = 7;
        assert_eq!(run(&mut changed, 1, false, true), (None, 0, 7));
        assert_eq!(run(&mut changed, 2, false, true), (Some(Some(b)), 2, 8));
        assert!(changed.turns.take(w.crew, 150_000));
        changed.turns.left = 4;
        assert_eq!(run(&mut changed, 3, opened, false), (None, 0, 4));
        let checks = if opened { 1 } else { 2 };
        assert_eq!(
            run(&mut changed, 4, opened, false),
            (None, checks, 24 - 8 * checks as usize)
        );
        if opened {
            assert_eq!(run(&mut changed, 5, true, false), (Some(Some(a)), 1, 4));
        } else {
            assert_eq!(run(&mut changed, 5, false, false), (None, 1, 4));
            assert_eq!(run(&mut changed, 6, false, false), (Some(Some(a)), 2, 8));
        }
    }
    let mut blocked = PutWorld::new().asm;
    assert_eq!(run(&mut blocked, 1, false, false), (None, 1, 4));
    assert_eq!(run(&mut blocked, 2, false, false), (Some(Some(a)), 2, 8));
    let mut busy = PutWorld::new().asm;
    assert_eq!(run(&mut busy, 1, false, true), (None, 1, 4));
    assert!(busy.turns.take(w.crew, 100_000));
    busy.turns.left = 8;
    assert_eq!(run(&mut busy, 2, false, true), (Some(Some(a)), 1, 0));
    assert_eq!(
        run(&mut PutWorld::new().asm, 1, true, true),
        (Some(Some(a)), 1, 4)
    );
}

/// #9342: exercise the real cursor and turn accounting at a negative 16 m cell edge.
/// Only the last position works, and only on a floor with the walk clear.
#[test]
fn i9342_the_walk_changes_between_search_turns() {
    use replica::kinds::sizes::Size;
    use sim::mover::Surface;
    let w = PutWorld::new();
    let hunt = Hunt::new(0);
    let centre = Vec3::new(-16_000_000, 0, 0);
    let foot = [centre.x, centre.z];
    let patch = |x| sim::ground::Piece {
        outline: vec![],
        vertices: vec![[x - 500, 0, -500], [x + 500, 0, -500], [x, 0, 500]],
        triangles: vec![[0, 1, 2]],
        ground: sim::gaits::Ground::Dry,
    };
    let floor = Surface::new(w.ground, vec![patch(-16_000)]);
    let recut = Surface::new(w.ground, vec![patch(30_000), patch(-16_000)]);
    let pit = Surface::new(w.ground, vec![patch(30_000)]);
    assert!(floor.holds(foot) && recut.holds(foot) && !pit.holds(foot));
    let post = |x: i64| {
        [
            [x, -50_000],
            [x + 100_000, -50_000],
            [x + 100_000, 50_000],
            [x, 50_000],
        ]
    };
    let empty = Fixed::new(vec![]);
    let far = Fixed::new(vec![post(40_000_000)]);
    let closed = Fixed::new(vec![post(centre.x - 50_000)]);
    let fallback = std::cell::Cell::new(false);
    let reads = std::cell::Cell::new(0);
    let run = |asm: &mut Assembly, k: i64, fx: &Fixed, ground: &Surface, carried: bool| {
        let record = search::Recording::default();
        let sizes = |_| (Some(Size::Standard), carried);
        let world = search::World {
            record: &record,
            load: w.load,
            floor: 0,
            sizes: &sizes,
            surface: &|_| {
                reads.set(reads.get() + 1);
                Some(ground)
            },
            fixed: &|_| Some(fx),
            installed: &|_| {
                assert!(ground.holds(foot));
                Some(fx)
            },
        };
        let things = vec![];
        let current = search::Current {
            world: &world,
            tree: &w.tree,
            site_boxes: &|| Some(vec![]),
            things: &|| &things,
            request: search::Request {
                ground: w.ground,
                parent: None,
                rests: false,
                joins: vec![],
                members: vec![],
                grips: vec![],
                apart: vec![],
                load: w.load,
                floor: 0,
                sizes: vec![sizes(w.bodies[0])],
                kinds: ("part".into(), "goal".into()),
                frames: [None; 2],
                placement: hunt.end,
            },
        };
        let sought = Sought {
            part: w.crew,
            goal: (w.crew, Some(1)),
            from: hunt.from,
            end: hunt.end,
            ends: hunt.ends(),
            carriers: hunt.carriers.clone(),
            stood: hunt.carriers.clone(),
        };
        let n = std::cell::Cell::new(0);
        let action = |p: [i64; 2], _: bool, t: &Tried| {
            n.set(n.get() + 1);
            record.walk(centre, centre, None);
            let free = ground.holds(foot) && {
                record.walk(centre, centre, Some(280_000));
                fx.hit(&post(centre.x - 50_000)).is_none()
            };
            if fallback.get() {
                if p[0] == 0 && !free && !carried {
                    t.blocked_walk.set(Some(Vec3::ZERO));
                }
                return None;
            }
            (free && !carried && p[0] == 41).then_some(centre)
        };
        let asks = Tries {
            pair_waiting: false,
            first_cost: 1,
            current: Some(&current),
            spots: &|_| {
                (0..if fallback.get() { 36 } else { 42 })
                    .map(|i| [i, 0])
                    .collect()
            },
            rounds: &|| false,
            leave: 0,
        };
        let a = Assembly::look(
            &mut asm.searches,
            &mut asm.turns,
            (w.crew, k * 50_000),
            sought,
            &|| None,
            (&asks, &action),
        );
        (a, n.get())
    };
    let mut asm = PutWorld::new().asm;
    assert_eq!(run(&mut asm, 1, &closed, &floor, false), (None, 12));
    // A temporary removal cannot restart the scan. Reinstalling the obstacle
    // before the last turn cannot make the mixed result reusable either.
    assert_eq!(run(&mut asm, 2, &empty, &floor, false), (None, 24));
    assert_eq!(run(&mut asm, 3, &closed, &floor, false), (Some(None), 6));
    assert_eq!(run(&mut asm, 4, &closed, &floor, false), (None, 12));
    assert_eq!(run(&mut asm, 5, &closed, &floor, false), (None, 24));
    assert_eq!(run(&mut asm, 6, &closed, &floor, false), (Some(None), 6));
    assert_eq!(run(&mut asm, 7, &closed, &recut, false), (Some(None), 0));
    assert_eq!(run(&mut asm, 8, &far, &recut, false), (None, 12));
    assert_eq!(run(&mut asm, 9, &empty, &floor, false), (None, 24));
    assert_eq!(
        run(&mut asm, 10, &empty, &floor, false),
        (Some(Some(centre)), 6)
    );
    assert_eq!(
        run(&mut asm, 11, &far, &recut, false),
        (Some(Some(centre)), 1)
    );
    assert_eq!(asm.turns.left, TRIES - 1);
    // Another crew gets this tick. Even the read comparison must wait.
    assert!(asm.turns.take(w.stranger, 12 * 50_000));
    reads.set(0);
    assert_eq!(run(&mut asm, 12, &far, &recut, false), (None, 0));
    assert_eq!(reads.get(), 0);
    assert!(
        asm.searching(w.crew),
        "a deadline can still cancel this put"
    );
    assert_eq!(
        run(&mut asm, 13, &far, &recut, false),
        (Some(Some(centre)), 1)
    );
    assert!(!asm.searching(w.crew));
    asm.ended(w.crew);
    assert!(!asm.searches.contains_key(&w.crew));
    // Compare a newly closed walk or changed footing against a fresh search.
    for (fx, ground, carried) in [
        (&closed, &floor, false),
        (&empty, &pit, false),
        (&empty, &floor, true),
    ] {
        let mut saved = PutWorld::new().asm;
        let mut fresh = PutWorld::new().asm;
        for k in 1..=3 {
            let _ = run(&mut saved, k, &empty, &floor, false);
        }
        for k in 4..=6 {
            let actual = run(&mut saved, k, fx, ground, carried);
            assert_eq!(actual, run(&mut fresh, k, fx, ground, carried));
            if k == 6 {
                assert_eq!(actual, (Some(None), 6));
            }
        }
    }
    // A missing floor short-circuits the box read. Once the floor is repaired,
    // even if it came back with a post in the way, ask both guards again.
    for (fx, answer) in [(&empty, Some(centre)), (&closed, None)] {
        let mut saved = PutWorld::new().asm;
        for k in 1..=3 {
            let _ = run(&mut saved, k, &empty, &pit, false);
        }
        assert_eq!(run(&mut saved, 4, &empty, &pit, false), (Some(None), 0));
        assert_eq!(run(&mut saved, 5, fx, &floor, false), (None, 12));
        assert_eq!(run(&mut saved, 6, fx, &floor, false), (None, 24));
        assert_eq!(run(&mut saved, 7, fx, &floor, false), (Some(answer), 6));
    }
    // The last ordinary try spends the whole second tick. On the next one
    // check the remembered blocked walk once, even if the obstacle was removed.
    fallback.set(true);
    for (fx, answer) in [(&closed, Some(Vec3::ZERO)), (&empty, None)] {
        let mut saved = PutWorld::new().asm;
        assert_eq!(run(&mut saved, 1, &closed, &floor, false), (None, 12));
        assert_eq!(run(&mut saved, 2, &closed, &floor, false), (None, 24));
        assert_eq!(run(&mut saved, 3, fx, &floor, false), (Some(answer), 1));
        assert_eq!(saved.turns.left, TRIES - 1);
    }
}

/// #9186: a way asked coarse to fine still asks every step of it, each once.
#[test]
fn a_way_asked_coarse_to_fine_misses_no_step() {
    for n in 1..=300 {
        let mut asked: Vec<i64> = crate::engine::coarse_to_fine(n).collect();
        asked.sort_unstable();
        assert_eq!(asked, (0..=n).collect::<Vec<_>>());
    }
}

/// #9202: with something between a crew and its place there is no straight way to any place beside it. A build's crew
/// is sent to the far side, where it has room to come straight on; a Soul's own put is told of none.
#[test]
fn a_crew_comes_round_to_a_place_with_something_between() {
    let crew = Id::new(replica::ids::Scope([0x75; 16]), 1).unwrap();
    for (round, at) in [(true, Some(Vec3::new(4_500_000, 0, 0))), (false, None)] {
        let mut hunt = Hunt::new(0);
        hunt.between = Some(([1_200_000, 2_600_000], round));
        let (mut asm, tried) = (PutWorld::new().asm, std::cell::Cell::new(0));
        let found = (1..=200).find_map(|k| hunt.tick(&mut asm, crew, k * 50_000, 1, &tried));
        assert_eq!(found, Some(at), "after {} places", tried.get());
    }
}

/// #9186: a search carried over ticks tries at most [`TRIES`] places in each, ends with the answer it would have in
/// one go whether it finds a place or none, tries nothing more while what it read stands, and begins again when
/// that changes. One begun again in the middle, as after a restart, ends the same.
#[test]
fn a_search_carried_over_ticks_is_bounded_and_answers_as_in_one_go() {
    let crew = Id::new(replica::ids::Scope([0x74; 16]), 1).unwrap();
    // Found late, found nowhere.
    for shut in [1_050_000, i64::MAX] {
        let hunt = Hunt::new(shut);
        let (whole, most) = hunt.whole();
        assert_eq!(whole.is_some(), shut != i64::MAX);
        assert!(most > 3 * TRIES, "takes some ticks: {most}");
        for restart in [false, true] {
            let mut asm = PutWorld::new().asm;
            let tried = std::cell::Cell::new(0);
            let (mut now, mut ticks) = (0, 0);
            let mut run = |asm: &mut Assembly, version, stop: usize| {
                let (before, mut n) = (tried.get(), 0);
                loop {
                    now += 50_000;
                    n += 1;
                    let was = tried.get();
                    let found = hunt.tick(asm, crew, now, version, &tried);
                    assert!(tried.get() - was <= TRIES, "one tick's tries");
                    if found.is_some() || n == stop {
                        ticks = n;
                        return (found, tried.get() - before);
                    }
                }
            };
            if restart {
                assert_eq!(run(&mut asm, 1, 2), (None, TRIES_BEGUN + TRIES));
                asm = PutWorld::new().asm;
            }
            assert_eq!(run(&mut asm, 1, 1_000), (Some(whole), most));
            // Asked every tick with nothing changed, it tries nothing.
            for _ in 0..40 {
                assert_eq!(run(&mut asm, 1, 1), (Some(whole), 0));
            }
            // The ground changed: once more, and no more than once.
            assert_eq!(run(&mut asm, 2, 1_000), (Some(whole), most));
            assert_eq!(run(&mut asm, 2, 1), (Some(whole), 0));
            assert_eq!(ticks, 1);
            // A carrier brought 38 µm nearer its place has not moved.
            let mut nudged = Hunt::new(shut);
            nudged.carriers[1].feet.z += 38;
            nudged.from.0.z += 19;
            nudged.end.1 = Quat::from_yaw_mdeg(1).unwrap();
            let was = tried.get();
            let found = nudged.tick(&mut asm, crew, 1_000_000_000, 2, &tried);
            assert_eq!((found, tried.get() - was), (Some(whole), 0));
            // Its place turned about where it is: another search.
            nudged.end.1 = Quat::from_yaw_mdeg(90_000).unwrap();
            nudged.tick(&mut asm, crew, 1_000_050_000, 2, &tried);
            assert!(tried.get() > was, "a turned place is searched for");
        }
    }
}

/// #9239: whether a part has a place to be fed from is asked once in a search that goes on, however many ticks it
/// takes, and once more in the next one; where there is a place, the search ends.
#[test]
fn a_search_asks_once_for_a_place_to_feed_from() {
    let crew = Id::new(replica::ids::Scope([0x74; 16]), 1).unwrap();
    let hunt = Hunt::new(i64::MAX);
    let mut asm = PutWorld::new().asm;
    let (tried, asked) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    let place = |there: bool| {
        asked.set(asked.get() + 1);
        there
    };
    let mut now = 0;
    for version in 1..=2 {
        let mut ticks = 0;
        loop {
            now += 50_000;
            if hunt.tick(&mut asm, crew, now, version, &tried).is_some() {
                break;
            }
            ticks += 1;
            let instead =
                Assembly::fed_instead(&mut asm.searches, crew, &mut || Some(place(false)));
            assert!(!instead, "no place, so it searches on");
        }
        assert!(ticks > 3, "takes some ticks: {ticks}");
        assert_eq!(asked.get(), version, "once a search");
    }
    assert_eq!(hunt.tick(&mut asm, crew, now + 50_000, 3, &tried), None);
    for _ in 0..2 {
        let unknown = Assembly::fed_instead(&mut asm.searches, crew, &mut || None);
        assert!(
            !unknown && asm.searching(crew),
            "not known yet: it searches on"
        );
    }
    assert!(Assembly::fed_instead(
        &mut asm.searches,
        crew,
        &mut || Some(place(true))
    ));
    assert!(!asm.searching(crew), "a search nobody needs has ended");
    let none = Assembly::fed_instead(&mut asm.searches, crew, &mut || Some(place(true)));
    assert!(!none && asked.get() == 3, "no search, nothing asked");
}

/// #9186: ten crews that wait cost a tick no more tries than one does, each in turn, and each has its answer.
#[test]
fn ten_waiting_crews_cost_a_tick_what_one_does() {
    let hunt = Hunt::new(i64::MAX);
    let (_, most) = hunt.whole();
    let scope = replica::ids::Scope([0x74; 16]);
    let crews: Vec<Id> = (1..=10).map(|n| Id::new(scope, n).unwrap()).collect();
    let mut asm = PutWorld::new().asm;
    let tried = std::cell::Cell::new(0);
    let mut done = std::collections::BTreeMap::new();
    for t in 1..=10 * most.div_ceil(TRIES) + 10 {
        let was = tried.get();
        let mut worked = Vec::new();
        for crew in crews
            .iter()
            .filter(|c| !done.contains_key(*c))
            .collect::<Vec<_>>()
        {
            let before = tried.get();
            if let Some(found) = hunt.tick(&mut asm, *crew, 50_000 * t as i64, 1, &tried) {
                done.insert(*crew, (found, t));
            }
            if tried.get() > before {
                worked.push(*crew);
            }
        }
        assert!(
            tried.get() - was <= TRIES,
            "tick {t} tries {}",
            tried.get() - was
        );
        assert!(worked.len() <= 1, "one crew a tick: {worked:?}");
        if t <= crews.len() {
            assert_eq!(worked, [crews[t - 1]], "each in turn");
        }
    }
    assert_eq!(done.len(), 10, "every crew has its answer: {done:?}");
    assert!(done.values().all(|(found, _)| found.is_none()));
    assert_eq!(tried.get(), 10 * most, "each searched once");
    // The first and the last ended within one round of each other: none waits for another's whole search.
    let ends: Vec<usize> = done.values().map(|(_, t)| *t).collect();
    assert!(
        ends.iter().max().unwrap() - ends.iter().min().unwrap() < 10,
        "{ends:?}"
    );
}

/// #9186: a put that needs no search takes no turn: ten crews whose parts go in are answered in the tick they ask in,
/// while another crew's search has that tick's turn and all its tries.
#[test]
fn puts_that_go_in_at_once_wait_for_no_search() {
    let mut w = PutWorld::new();
    let hunt = Hunt::new(i64::MAX);
    let scope = replica::ids::Scope([0x74; 16]);
    let searching = Id::new(scope, 11).unwrap();
    let tried = std::cell::Cell::new(0);
    assert_eq!(hunt.tick(&mut w.asm, searching, w.now, 1, &tried), None);
    assert_eq!(w.asm.turns.left, 0, "the tick's tries are spent");
    for n in 1..=10 {
        let crew = Id::new(scope, n).unwrap();
        let (goal, held) = ((crew, Some(1)), hunt.from.0);
        assert!(!w.asm.waits_turn(crew, goal, held, &hunt.carriers, w.now));
    }
    let now = w.now;
    let put = w.put(1_800_000, [900_000, 900_000]);
    assert!(put.is_ok(), "{put:?}");
    assert_eq!(w.now, now, "in the tick it was asked in");
    // The search has its turn at the next tick as before.
    let before = tried.get();
    hunt.tick(&mut w.asm, searching, now + 50_000, 1, &tried);
    assert_eq!(tried.get() - before, TRIES);
}

/// #9186: crews that ask only every other tick, out of step with each other, each have their turns.
#[test]
fn crews_that_ask_every_other_tick_starve_nobody() {
    let scope = replica::ids::Scope([0x74; 16]);
    let [a, b, c] = [1, 2, 3].map(|n| Id::new(scope, n).unwrap());
    for asks in [
        vec![[Some(a), None], [Some(b), None]],
        vec![[Some(a), Some(b)], [Some(c), None]],
    ] {
        let mut turns = Turns::default();
        let mut had: BTreeMap<Id, usize> = BTreeMap::new();
        for t in 0..60 {
            let mut served = 0;
            for crew in asks[t % 2].iter().flatten() {
                if turns.take(*crew, 50_000 * t as i64) {
                    *had.entry(*crew).or_default() += 1;
                    served += 1;
                }
            }
            assert!(served <= 1, "one a tick");
        }
        let crews = asks.iter().flatten().flatten().count();
        assert_eq!(had.len(), crews, "{had:?}");
        assert!(had.values().all(|n| *n >= 60 / 4 - 1), "{had:?}");
    }
    // One answered at each of its turns and asking again has no turn before the other's.
    let mut turns = Turns::default();
    let mut whose = Vec::new();
    for t in 0..6 {
        for crew in [a, b] {
            if turns.take(crew, 50_000 * t) {
                whose.push(crew);
                turns.answered(crew);
            }
        }
    }
    assert_eq!(whose, [a, b, a, b, a, b]);
}

/// #9186: a build's refused put is asked again a second later while its crew is where it was, at once when it is
/// not, and what it was told, tested against and offered stays as it was meanwhile.
#[test]
fn a_refused_put_that_searched_is_kept_for_a_second() {
    let mut w = PutWorld::new();
    let target = Vec3::new(10_000_000, 0, 0);
    let r = w
        .put_at(1_870_000, [960_000, 960_000], target)
        .expect_err("carry closer first");
    let asked = |x| Asked {
        part: w.crew,
        goal: (w.ground, 1),
        held: Vec3::ZERO,
        crew: vec![(w.bodies[0], w.crew, Some(Vec3::new(x, 0, 0)))],
    };
    let (crew, now) = (w.crew, w.now);
    w.asm.keep_put(crew, asked(0), &r, now);
    let kept = |asm: &mut Assembly, x, at, late| asm.kept_put(crew, &asked(x), at, late);
    assert_eq!(
        kept(&mut w.asm, 0, now + ASKED_AGAIN - 1, false),
        Some(r.clone())
    );
    assert_eq!(kept(&mut w.asm, 0, now + ASKED_AGAIN, false), None);
    assert_eq!(
        kept(&mut w.asm, 0, now + ASKED_AGAIN, true),
        Some(r.clone())
    );
    // A carrier brought to its place by micrometres has not moved.
    assert_eq!(kept(&mut w.asm, SHIFTED, now, false), Some(r.clone()));
    assert_eq!(
        kept(&mut w.asm, SHIFTED + 1, now, true),
        None,
        "its crew has moved"
    );
    // One that searched nothing is asked again at the next tick, and stands until that is answered.
    w.asm.searched = None;
    w.asm.keep_put(crew, asked(0), &r, now);
    assert_eq!(kept(&mut w.asm, 0, now, false), None);
    assert_eq!(kept(&mut w.asm, 0, now, true), Some(r));
    w.asm.put_ended(crew, None);
    assert_eq!(kept(&mut w.asm, 0, now, true), None, "it went in");
}

#[test]
fn a_far_put_names_an_admitted_nearer_carry_position_without_moving() {
    let mut w = PutWorld::new();
    let before = w.tree.to_state();
    let target = Vec3::new(10_000_000, 0, 0);
    let r = w
        .put_at(1_870_000, [960_000, 960_000], target)
        .expect_err("carry closer first");
    assert_eq!(r.name, "part.out-of-reach");
    assert_eq!(w.tree.to_state(), before);
    assert!(!w.asm.busy(w.crew));
    // The refusal itself names the nearer place an agent carries the crew to (agents build from facts).
    let p = advised(&r);
    assert!(
        p.x > 5_000_000
            && i128::from(p.x - target.x).pow(2) + i128::from(p.z - target.z).pow(2)
                <= i128::from(PUT_REACH).pow(2)
    );
}
