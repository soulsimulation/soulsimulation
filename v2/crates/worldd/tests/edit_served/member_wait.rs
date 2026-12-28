//! #8717: why a joined build waits is a published fact. The reason is in the build's `souls:member-waiting` and on
//! the build's own node, which is what a member's `look` reads, and it goes when the work goes on. A put refused
//! because a body is in the way states that body, where the refusal is made: never the carrier who would have walked.
//! A thing at rest beside the same way is refused earlier, by the walk the feed plans, with another name: that refusal
//! states the thing and no body. A build stopped before its put, a body where its crew would carry the part to, says why
//! too.
use super::member_bay::{field, install_presets, number, pinned, place, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;
use replica::effects::{Body, Change, read_id};
use sim::activity::F_MEMBER_WAIT;
use sim::activity::carry::Load;
use std::collections::BTreeSet;
use worldd::assembly::in_slot;

mod leave_braces;

/// A thing nobody carries stands beside the way of the carrier who walks the part in. The feed finds no ground for that
/// walk and the put is refused as out of reach, the feed's own refusal inside its words: its name and words are as
/// they were, and it states that it was tested against what is at rest, which thing, and no body. The reason is on the
/// build's node while it waits, and Leave is accepted. After a restart the node's field is what the world says then, or
/// empty: never what it said before.
#[test]
fn a_put_stopped_by_a_thing_at_rest_says_the_thing_and_no_body() {
    let clear = waits("member-wait-clear-a", None);
    waits("member-wait-thing", Some((Blocker::Thing, clear)));
}

/// The same wait, and then every member leaves: once none is left, the build's node says no wait.
#[test]
fn a_wait_does_not_outlive_its_last_member() {
    let clear = waits("member-wait-clear-c", None);
    waits("member-wait-thing-leave", Some((Blocker::Thing, clear)));
}

/// #6034: the original single fixed block closes one end. The crew feeds from the other
/// without waiting for the creator to move anything.
#[test]
fn a_fixed_block_beside_one_feed_leaves_the_other_end_open() {
    let clear = waits("member-wait-clear-other", None);
    let other = waits("member-wait-other-end", Some((Blocker::Fixed, clear)));
    assert!(
        (clear.from.x - testworld::SITE_X * 1000).signum()
            != (other.from.x - testworld::SITE_X * 1000).signum()
    );
}

/// #9384: the original one-pallet case now seats at the other end.
/// Leave the pallet and the carrying crew alone during the detour.
#[test]
fn i9384_one_pallet_leaves_the_opposite_feed_open() {
    let clear = waits("member-wait-clear-pallet", None);
    let other = waits("member-wait-pallet-end", Some((Blocker::Thing, clear)));
    let side = |way: Way| (way.from.x - testworld::SITE_X * 1000).signum();
    assert_eq!(side(other), -side(clear));
}

/// #9331: the cloth cannot go through the post. Restart while all four
/// carriers are still looking for a way in, with the notice on the node.
#[test]
fn i9331_a_search_speaks_once_and_a_restart_retracts_its_notice() {
    let clear = waits("shade-wait-clear-search", None);
    waits("shade-wait-search", Some((Blocker::Fixed, clear)));
}

/// #9342: taking the extra block away while the joist is held leaves two
/// short searches with a walk between them. Neither needs a notice. Count
/// real progress toward the same slot between lift and the recorded refusal.
#[test]
fn i9342_the_crew_advances_between_short_searches() {
    let clear = waits("member-wait-clear-search", None);
    waits("member-wait-search", Some((Blocker::Fixed, clear)));
}

/// #8717 part 1b. A thing that cannot be carried away stands beside the way of the carrier who walks the part in. The
/// put is refused for it, and the test says which refusal that is. Ten seconds of world time on, the world asks the
/// ordinary set-down: the part rests on the ground, nobody holds it, the place is passed over and the build's node
/// says so with the same reason and fact. It is not taken up again while the thing stands. When the creator takes
/// the thing away the place is tried again and the part is seated.
#[test]
fn a_build_stopped_for_good_sets_its_part_down_and_goes_on_when_the_thing_is_gone() {
    let clear = waits("member-wait-clear-d", None);
    waits("member-wait-fixed", Some((Blocker::Fixed, clear)));
}

/// #8717 part 1b, a leave in that wait. Asked before the ten seconds are up, the leaver's own step sets the part down
/// and the place is not passed over. Asked as the world's set-down begins, the leave is answered when the load rests
/// and the place is passed over as decided.
#[test]
fn a_carrier_who_leaves_a_build_stopped_for_good_is_let_go_with_the_part_at_rest() {
    let clear = waits("member-wait-clear-e", None);
    waits("member-wait-fixed-leave", Some((Blocker::Fixed, clear)));
    waits(
        "member-wait-fixed-leave-late",
        Some((Blocker::Fixed, clear)),
    );
}

/// #8717 part 1b, the set-down is refused, and the crew has no place aside. A body stands under the held part when the
/// ten seconds are up: the part stays
/// in its crew's hands, and the build says that refusal, once, with the body it names and no fact of its own. Once the
/// body has walked off the same ask goes through: the part rests and the place is passed over.
#[test]
fn a_set_down_refused_for_a_body_is_the_builds_wait_until_the_body_goes() {
    let clear = waits("member-wait-clear-f", None);
    let held = Some((Blocker::Fixed, clear));
    waits("member-wait-fixed-refused-held", held);
}

/// #9242: the same body stays for good. Its crew carries the part aside, sets it down there and has its hands free; the
/// place is passed over as ever, and nobody but the crew has moved.
#[test]
fn i9242_a_part_over_a_body_that_stays_is_carried_aside_and_set_down() {
    let clear = waits("member-wait-clear-aside", None);
    let stays = Some((Blocker::Fixed, clear));
    waits("member-wait-fixed-refused-stays", stays);
}

/// #9242: nobody is in the way, but something lies under the held part and the part would tip on it. Its crew carries it
/// aside, sets it down there and has its hands free; the place is passed over as ever.
#[test]
fn i9242_a_part_that_would_tip_once_its_place_is_given_up_is_carried_aside_and_set_down() {
    let clear = waits("member-wait-clear-tips", None);
    let tips = Some((Blocker::Fixed, clear));
    waits("member-wait-fixed-refused-tips", tips);
}

/// #8717 part 1b, a carrier asks to leave while that set-down is refused: its crew says the same reason, the leave is
/// answered once the body has gone and the part rests, and the place is not passed over.
#[test]
fn a_carrier_who_leaves_while_the_set_down_is_refused_is_told_why_and_let_go() {
    let clear = waits("member-wait-clear-g", None);
    waits(
        "member-wait-fixed-refused-leave",
        Some((Blocker::Fixed, clear)),
    );
}

#[test]
fn i9356_a_blocked_departure_expires_or_cancels_without_surrendering_a_hand() {
    let clear = waits("member-wait-clear-departure", None);
    waits(
        "member-wait-fixed-refused-stopped-leave",
        Some((Blocker::Fixed, clear)),
    );
}

pub(super) fn leave_wire(hand: &mut Hand, parent: Id, expiry: i64, cancel: bool) {
    let replaces = cancel.then_some(hand.sequence);
    hand.sequence += 1;
    let request = Intent {
        actor: Actor::Soul(hand.soul),
        verb: Name::new(if cancel {
            "souls:cancel"
        } else {
            "activity:leave"
        })
        .unwrap(),
        target: (!cancel).then_some(Target::Node(parent)),
        parameters: BTreeMap::new(),
        sequence: hand.sequence,
        basis: basis(hand.lineage, 0),
        expiry,
        resources: vec![],
        fallbacks: vec![],
        replaces,
        body: None,
        reflex: false,
    };
    let bytes = encode(&request.to_value()).unwrap();
    hand.s
        .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    hand.s.write_all(&bytes).unwrap();
    clock_sent(&hand.s, hand.clock.as_ref(), hand.soul, hand.sequence);
}

#[test]
#[ignore = "nightly: watched for 60 s of world time"]
fn i9356_a_leave_asked_over_a_beam_laid_under_the_carried_part() {
    waits("member-leave-offset-350", None);
}

/// The same on a timber shade: no rule of it is the deck's.
#[test]
fn i9356_a_blocked_departure_on_a_shade_expires_or_cancels_without_surrendering_a_hand() {
    let clear = waits("shade-wait-clear-departure", None);
    waits(
        "shade-wait-fixed-refused-stopped-leave",
        Some((Blocker::Fixed, clear)),
    );
}

#[test]
fn i9373_a_private_build_keeps_its_leave_until_the_load_can_rest() {
    let clear = waits("member-wait-clear-private", None);
    waits(
        "member-wait-fixed-refused-private-leave",
        Some((Blocker::Fixed, clear)),
    );
}

/// #8717 part 1b, a restart at each stage: while the ten seconds are counted, while the part is on its way down, and
/// after the place is passed over. The count and the passed-over places are not kept over it: the build finds the same
/// reason again, counts once more, sets the part down and passes the place over, and goes on when the thing is gone.
#[test]
fn a_restart_at_any_stage_of_that_wait_costs_one_more_count() {
    let clear = waits("member-wait-clear-h", None);
    for tag in [
        "member-wait-fixed-restart-count",
        "member-wait-fixed-restart-lowering",
        "member-wait-fixed-restart-passed",
    ] {
        waits(tag, Some((Blocker::Fixed, clear)));
    }
}

/// #8717 part 2, a body that never walks off by itself. A body that is no member stands beside the way and stays: a
/// minute of world time from the first refusal the world sets the part down, and the build says the place is passed
/// over until that body has moved, with the same reason, naming the same body. Nothing moved the body. When its own
/// Soul walks it off, the place is tried again and the part is seated.
#[test]
fn a_body_that_stays_in_the_way_is_waited_for_a_minute_and_the_place_tried_again_when_it_goes() {
    let clear = waits("member-wait-clear-i", None);
    waits("member-wait-body-stays", Some((Blocker::Body, clear)));
}

/// #9197, the body beside the way is a member of the build who joins while the crew waits, holds nothing and idles. It is
/// walked off with no command of its own, and the put goes on: the place is never passed over. It was so before #9197.
#[test]
fn i9197_an_idle_member_in_the_way_of_the_part_is_walked_off_and_the_part_seated() {
    let clear = waits("member-wait-clear-l", None);
    waits("member-wait-member-idle", Some((Blocker::Body, clear)));
}

/// #8717, the body beside the way is a member of the build and none of the crew that holds the part: it joins while they
/// wait, an apple in its hand. The world walks a member with empty hands out of a crew's way, and this one it leaves
/// where it stands, so its move is not waited for: the build says the place is passed over until a minute has passed,
/// and takes the part up again a minute on, with that member still where it stood.
#[test]
fn a_member_outside_the_crew_who_stays_in_the_way_has_the_place_tried_again_a_minute_later() {
    let clear = waits("member-wait-clear-m", None);
    waits("member-wait-member-stays", Some((Blocker::Body, clear)));
}

/// #9197, a member of the build who holds nothing stands under the held part when the world sets it down. It joined once
/// and decides nothing, so it is walked off with no command of its own, the part rests and the place is passed over. A
/// stranger there is waited for ([`a_set_down_refused_for_a_body_is_the_builds_wait_until_the_body_goes`]).
#[test]
fn i9197_an_idle_member_under_a_part_the_build_sets_down_is_walked_off() {
    let clear = waits("member-wait-clear-n", None);
    waits(
        "member-wait-fixed-refused-idle",
        Some((Blocker::Fixed, clear)),
    );
}

/// #8717 part 2, a thing that can be carried away stands beside the way and nobody takes it: a minute of world time
/// from the first refusal the part is set down and the place passed over until that thing is moved. It is not taken up
/// again while the thing stands. When the thing is taken away the place is tried again and the part is seated.
#[test]
fn a_thing_that_can_be_carried_away_is_waited_for_a_minute_and_the_place_tried_again_when_it_goes()
{
    let clear = waits("member-wait-clear-j", None);
    waits("member-wait-thing-taken", Some((Blocker::Thing, clear)));
}

/// #8717 part 3, the next ready place. Two places are open; a thing that cannot be carried away is beside the way into
/// the first. Once that place is passed over the build takes its part to the other, and seats it there: the first is
/// left empty and the thing where it was.
#[test]
fn a_build_whose_place_is_passed_over_takes_the_next_ready_place() {
    let clear = waits("member-wait-clear-k", None);
    waits("member-wait-fixed-next", Some((Blocker::Fixed, clear)));
}

/// #8717, a body that is no member stands where the part itself goes, not beside the way: here a foot of the shade's
/// first bent. The refusal names that body and the wait has the same end: the place is passed over and the
/// bent goes to the plan's other place while the body still stands there.
#[test]
fn a_body_standing_where_the_part_goes_is_named_and_waited_for_a_minute() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits("shade-wait-occupied", Some((Blocker::Body, nowhere)));
}

const DECK: (&str, &str) = (
    "construction/deck_single.json",
    "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
);
const SHADE: (&str, &str) = (
    "carpentry/shade_site.json",
    "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
);

/// #9380. The stool blocks the exact station. The bystander keeps the
/// nearby points until it walks away. The stool and the joins stay put.
#[test]
fn i9380_a_builder_uses_the_nearby_place_as_soon_as_its_occupant_moves() {
    station_kept("station-near", DECK, "sheet_1_2", true, 0);
}

#[test]
fn i9380_departure_ends_the_wait_at_a_nearby_place() {
    station_kept("station-leave-near", DECK, "sheet_1_2", true, 0);
}

/// When a second person keeps the same places, the old name must go.
#[test]
fn i9380_a_second_bystander_keeps_the_same_station() {
    station_kept("station-next-near", DECK, "sheet_1_2", true, 0);
}

/// After a restart the same joins can walk on as soon as the bystander leaves.
#[test]
fn i9380_after_restart_the_original_crew_tries_the_same_station() {
    station_kept("station-again-near", DECK, "sheet_1_2", true, 0);
}

/// #9185: a Soul stands where a carrier of one sheet must stand and walks off 15 s after the build named it.
#[test]
fn a_build_goes_on_when_a_bystander_leaves_a_builders_station() {
    station_kept("station-goes", DECK, "sheet_1_2", true, 0);
}

/// #9185: a Soul sits on a stool that stands where a carrier must stand. The build names the sitter (#8143: the room
/// round one in a seat reaches the part itself) and asks nobody to join again. The sitter gets up and goes; the stool
/// stays, so the ground itself leads nowhere there, and the build says that. The stool is taken away, and the build
/// finishes with the joins it had.
#[test]
fn a_build_goes_on_when_a_sitter_and_its_stool_are_gone_from_a_builders_station() {
    station_kept("station-stool", DECK, "sheet_1_2", true, 0);
}

/// #9185: the same Soul never leaves: the deck is built but for the place that needs that station.
#[test]
fn a_build_fills_every_other_place_while_a_bystander_stays_on_a_station() {
    station_kept("station-stays", DECK, "sheet_1_2", false, 1);
}

/// #11082: the Soul on that station joins the build. It is too short to lift the part there in the other's stead, and it
/// has nothing else to do: it stands back with no command of its own, and the build is finished.
#[test]
fn i11082_a_member_too_short_for_the_part_stands_back_from_the_station_it_shuts() {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = pinned(&kinds.join(DECK.0), DECK.1);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let tag = "station-joined";
    let mut b = building(
        tag,
        (DECK.0, slots),
        |_| (),
        Some("shortest"),
        |w, stock, opener, _| {
            let (at, axis, end) = end_of(w, stock["sheet_1_2"]);
            let [dx, dz] = Load::stand_at([0, 0], axis, [end, 0]);
            opener.walk_to(w.ground, Vec3::new(at.x + dx, 0, at.z + dz));
            assert_eq!(socket_end(&mut opener.s).kind, 1, "{tag}: to the station");
        },
    );
    let (w, parent) = (&b.w, b.parent);
    let by = body_of(w, b.opener.soul);
    let stood = body_at(w, by);
    let named = format!("{} is in the way", replica::world_model::show(by));
    let until = |what: &str, secs: u64, done: &dyn Fn() -> bool| {
        let from = world_tick(w);
        while !done() {
            let since = world_since(w, from);
            if since >= Duration::from_secs(secs) {
                let live = served_copy(w).0;
                let set = |k: &u64| in_slot(live.tree(), b.site, *k).is_some();
                let left: Vec<u64> = (1..=slots.len() as u64).filter(|k| !set(k)).collect();
                for (at, s) in waits_since(w, 0, parent) {
                    eprintln!("{tag}: {at} {s:?}");
                }
                panic!(
                    "{tag}: {what}: {left:?} left, {:?} at {:?}",
                    said_on(w, parent),
                    body_at(w, by)
                );
            }
            pass(w, Duration::from_millis(500));
        }
        eprintln!("{tag}: {what} after {:?}", world_since(w, from));
    };
    until("it is named", 240, &|| {
        (waits_since(w, 0, parent).iter()).any(|(_, s)| s.words.contains(&named))
    });
    assert_eq!(body_at(w, by), stood, "{tag}: nobody moved it before");
    let got = b.opener.act("activity:join", parent, BTreeMap::new());
    assert_eq!(got.kind, 1, "{tag}: {got:?}");
    let asked = b.opener.sequence;
    until("the build is finished", 300, &|| {
        let live = served_copy(w).0;
        (1..=slots.len() as u64).all(|k| in_slot(live.tree(), b.site, k).is_some())
    });
    for (at, s) in waits_since(w, 0, parent) {
        eprintln!("{tag}: {at} {s:?}");
    }
    let end = body_at(w, by);
    assert!(flat(end, stood) > 100_000, "{tag}: it stood back: {end:?}");
    assert_eq!(b.opener.sequence, asked, "{tag}: by no command of its own");
}

/// #9142: five build a timber shade, one of them too short to reach its cloth once that is over the rails, and the cloth is
/// carried by `carry` together. Who holds it on its way, and what the build says at its end, or once it waits for others.
fn a_cloth_over_the_reach_of_one(tag: &str, carry: u64) -> (BTreeSet<Id>, Id, Option<Wait>) {
    use sim::activity::carry::grips::{GRIPS, Holds};
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = pinned(&kinds.join(SHADE.0), SHADE.1);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let mut cloth = None;
    let mut b = building(
        tag,
        (SHADE.0, slots),
        |entries| {
            let file = entries.join("shade_cloth.json");
            let text = std::fs::read_to_string(&file).unwrap();
            let crew = format!("\"default\": {carry},");
            assert_eq!(text.matches("\"default\": 4,").count(), 2);
            std::fs::write(file, text.replace("\"default\": 4,", &crew)).unwrap();
        },
        Some("short"),
        |_, stock, _, _| cloth = Some(stock["cloth"]),
    );
    let (w, parent, cloth) = (&b.w, b.parent, cloth.unwrap());
    let got = b.opener.act("activity:join", parent, BTreeMap::new());
    assert_eq!(got.kind, 1, "{tag}: {got:?}");
    let is_in = |k: &u64| in_slot(served_copy(w).0.tree(), b.site, *k).is_some();
    let nobody = || said_on(w, parent).filter(|s| s.name == "member.nobody-reaches");
    let from = world_tick(w);
    let left = |slots: u64| (1..=slots).filter(|k| !is_in(k)).count();
    while left(5) > 0 && nobody().is_none() {
        let since = world_since(w, from);
        assert!(
            since < Duration::from_secs(400),
            "{tag}: {} left, {:?}",
            left(5),
            said_on(w, parent)
        );
        pass(w, Duration::from_millis(500));
    }
    let mut held = BTreeSet::new();
    for e in logged(w).iter().flat_map(|p| &p.effects) {
        for v in e.events.iter().flatten() {
            if v.name.as_str() == GRIPS {
                let holds = Holds::read(&Value::Map(v.fields.clone())).unwrap();
                if holds.load == cloth {
                    held.extend(holds.holds.iter().map(|g| g.body));
                }
            }
        }
    }
    eprintln!("{tag}: {} left, {:?}", left(5), said_on(w, parent));
    assert_eq!(left(5), usize::from(nobody().is_some()), "{tag}");
    (held, body_of(w, b.opener.soul), nobody())
}

/// Four who reach it are there: they carry it, and the one too short for it is never sent to a grip of it.
#[test]
fn i9142_who_does_not_reach_a_part_in_its_place_is_not_sent_to_it() {
    let (held, short, said) = a_cloth_over_the_reach_of_one("reach-four", 4);
    assert_eq!((held.len(), said), (4, None));
    assert!(!held.contains(&short), "{held:?}");
}

/// It takes five, and four of them reach it: the build says so, and how tall one is who would, before anybody lifts it.
#[test]
fn i9142_a_part_that_too_few_reach_in_its_place_is_never_lifted() {
    let (held, _, said) = a_cloth_over_the_reach_of_one("reach-five", 5);
    let words = said.expect("it says so").words;
    assert!(held.is_empty(), "{held:?}");
    assert!(
        words.contains("4 of this build do; next: 1 more join, at least 1721 mm tall"),
        "{words}"
    );
}

/// Where loose part `id` lies, which way it is long, and how far from its middle those at its ends stand, µm.
fn end_of(w: &Seeded, id: Id) -> (Vec3, [i64; 2], i64) {
    let live = served_copy(w).0;
    let tree = live.tree();
    let n = tree.node(tree.handle(id).unwrap()).unwrap();
    let kind = n.kind().as_str().split('@').next().unwrap();
    let entries = seeded_entries(w);
    let load = Load::of(&entries.iter().find(|(k, _)| k == kind).unwrap().1).unwrap();
    let pose = n.place().unwrap();
    let axis = load.lies_along(pose.orientation).unwrap().unwrap();
    (pose.position, axis, load.places()[1])
}

/// A body that is no member of the build stands beside that way, and later walks off. A member who holds nothing
/// leaves during the wait.
#[test]
fn a_put_stopped_by_a_body_says_that_body_and_the_wait_ends_when_it_goes() {
    let clear = waits("member-wait-clear-b", None);
    waits("member-wait-body", Some((Blocker::Body, clear)));
}

/// A body that is no member stands where a carrier of the lifted part would come to stand as its crew brings the part
/// to where it goes in from. That carrier cannot get to its place: its follow ends (#8776), it stands holding the part,
/// and the build says within 30 s of world time of the lift, on its own node as any other wait, that the part's way is
/// blocked and by which body.
#[test]
fn a_build_stopped_on_its_approach_says_why() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits("member-wait-approach", Some((Blocker::Approach, nowhere)));
}

/// #9545: the same with a body that is private to its own Soul. Who may read the build may read its wait, so the build
/// says that somebody is in the way: its event names nobody, its node has no body, and no words have its id.
#[test]
fn i9545_a_build_stopped_by_one_its_members_may_not_see_says_somebody() {
    waits(
        "member-wait-approach-kept",
        Some((Blocker::Approach, NOWHERE)),
    );
}

/// #8776: as [`a_build_stopped_on_its_approach_says_why`], and then the body on the carrier's place is asked to walk
/// off by its own Soul, and does: the carrier, whose follow ended by name, no longer hems it in. Its place free, the
/// carrier takes it with no new command, and the build goes on and seats the part.
#[test]
fn a_body_on_a_carriers_place_walks_off_and_the_carrier_takes_its_place() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits("member-wait-taken", Some((Blocker::Taken, nowhere)));
}

/// #8143: a body that is no member stands over the loose part the build would take, where that part rises. The part is
/// not taken up to hang there: the build says within 10 s whose body it is, and takes the part when it has walked off.
#[test]
fn a_part_a_body_stands_over_is_waited_for_by_name() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits("member-wait-pickup", Some((Blocker::Pickup, nowhere)));
}

/// #9545: the same with a body that is private to its own Soul. This wait names the body in its words alone, and they
/// say somebody.
#[test]
fn i9545_a_part_stood_over_by_one_the_members_may_not_see_is_waited_for_as_somebodys() {
    waits("member-wait-pickup-kept", Some((Blocker::Pickup, NOWHERE)));
}

/// #8143: the same with a member of the build that holds something, so the build does not send it off: the place waits
/// and says whose body it is; the part is taken when that member has left and walked away.
#[test]
fn a_part_a_member_at_other_work_stands_over_is_waited_for_by_name() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits(
        "member-wait-pickup-member-stays",
        Some((Blocker::Pickup, nowhere)),
    );
}

/// #9257: the same with nothing in its hand. It joined once and decides nothing, so it is walked off with no command of
/// its own, and the only part of its kind is taken up and seated.
#[test]
fn i9257_an_idle_member_over_the_only_part_is_walked_off_and_the_part_seated() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits(
        "member-wait-pickup-member",
        Some((Blocker::Pickup, nowhere)),
    );
}

const NOWHERE: Way = Way {
    from: Vec3::ZERO,
    to: Vec3::ZERO,
    other: Vec3::ZERO,
};

#[test]
fn i9419_retiring_a_holder_releases_only_the_survivor() {
    waits(
        "member-wait-clears-retire-lift-held",
        Some((Blocker::Lift, NOWHERE)),
    );
}

#[test]
fn i9419_retiring_the_whole_shade_crew_keeps_the_last_hand_until_transfer() {
    waits("shade-retire-lift-held", Some((Blocker::Lift, NOWHERE)));
}

#[test]
fn i9419_a_disconnected_holder_becomes_a_bystander_at_the_pickup() {
    waits("member-wait-away-lift-held", Some((Blocker::Lift, NOWHERE)));
}

#[test]
fn i9419_retiring_before_the_return_does_not_drop_the_shade() {
    waits("shade-removed-lift-held", Some((Blocker::Lift, NOWHERE)));
}

#[test]
fn i9419_original_pair_restart() {
    waits(
        "member-wait-restart-lift-held",
        Some((Blocker::Lift, NOWHERE)),
    );
}

#[test]
fn i9419_leave_after_timeout() {
    waits(
        "member-wait-depart-lift-held",
        Some((Blocker::Lift, NOWHERE)),
    );
}

#[test]
fn i9419_leave_at_timeout() {
    waits(
        "member-wait-at-limit-lift-held",
        Some((Blocker::Lift, NOWHERE)),
    );
}

#[test]
fn i9419_the_source_clears_on_the_minute_tick() {
    waits(
        "member-wait-clears-lift-held",
        Some((Blocker::Lift, NOWHERE)),
    );
}

/// At a minute the build passes the place over once. While a bystander
/// remains over the stock, both workers keep holding it. Once the person
/// walks clear the same crew returns the stock and works both places.
#[test]
fn a_lift_a_body_holds_for_a_minute_is_ended_and_another_place_worked() {
    waits("member-wait-lift-held", Some((Blocker::Lift, NOWHERE)));
}

/// #9242: the one over the stock joins the build then. A member who stands idle there is sent off by the build, with no
/// command of its own, and the stock comes down.
#[test]
fn i9242_a_member_under_a_lift_that_was_ended_is_walked_off() {
    waits(
        "member-wait-joins-lift-held",
        Some((Blocker::Lift, NOWHERE)),
    );
}

/// #9219 on a plan that is no rack: the shade's cloth, with no other place to work.
#[test]
fn a_shades_lift_a_body_holds_for_a_minute_is_ended_and_tried_again() {
    waits("shade-lift-held", Some((Blocker::Lift, NOWHERE)));
}

/// #9219: the body goes on within ten seconds: the same lift goes on, nothing is set down and no place is passed over.
#[test]
fn a_body_that_goes_by_costs_a_lift_nothing() {
    waits("member-wait-lift-goes-by", Some((Blocker::Lift, NOWHERE)));
}

/// #9257 on a build that is no rack: the shade's only cloth.
#[test]
fn i9257_an_idle_member_over_the_shades_only_cloth_is_walked_off() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits("shade-wait-pickup-member", Some((Blocker::Pickup, nowhere)));
}

/// #9257: one who has nowhere to walk to holds up that place alone. The build says who is over the part, passes the place
/// over, and lets the crew go.
#[test]
fn i9257_a_place_whose_idle_member_has_nowhere_to_go_is_passed_over() {
    let nowhere = Way {
        from: Vec3::ZERO,
        to: Vec3::ZERO,
        other: Vec3::ZERO,
    };
    waits(
        "member-wait-pickup-member-shut",
        Some((Blocker::Pickup, nowhere)),
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Blocker {
    Thing,
    /// A thing that cannot be carried away.
    Fixed,
    Body,
    Approach,
    /// As `Approach`, and the body walks off (#8776).
    Taken,
    /// A body over the loose part.
    Pickup,
    /// A body that comes over the part as its lift begins.
    Lift,
}

/// Where the carrier who walks the part in walked, in the same build with nothing in the way: from where it stood as
/// the part's set-in began to where it stood as the part was seated; and where the other carrier stood then.
#[derive(Clone, Copy, Debug)]
pub(super) struct Way {
    from: Vec3,
    to: Vec3,
    other: Vec3,
}

impl Way {
    /// The point `off` µm to the side of the way's middle, on the side farther from the other carrier: clear of
    /// where the crew comes from and of where the part goes.
    fn beside(&self, off: i64) -> Vec3 {
        let (dx, dz) = (self.to.x - self.from.x, self.to.z - self.from.z);
        let len = ((dx as f64).hypot(dz as f64)).max(1.0);
        let at = |sign: i64| {
            let px = (-(dz as f64) / len * (off * sign) as f64).round() as i64;
            let pz = ((dx as f64) / len * (off * sign) as f64).round() as i64;
            Vec3::new(
                (self.from.x + self.to.x) / 2 + px,
                0,
                (self.from.z + self.to.z) / 2 + pz,
            )
        };
        let (a, b) = (at(1), at(-1));
        if flat(a, self.other) >= flat(b, self.other) {
            a
        } else {
            b
        }
    }
}

/// One published wait, as read from the event or from the node's field.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Wait {
    name: String,
    words: String,
    /// 0: things at rest; 1: a body.
    tested: Option<u64>,
    body: Option<Id>,
    thing: Option<Id>,
    loose: bool,
}

fn wait_of(f: &BTreeMap<u64, Value>) -> Wait {
    let text = |k: u64| match f.get(&k) {
        Some(Value::Bytes(b)) => String::from_utf8(b.clone()).unwrap(),
        None => String::new(),
        other => panic!("field {k}: {other:?}"),
    };
    let id = |k: u64| f.get(&k).map(|v| read_id(v).unwrap());
    // #9545: the event says somebody for a body kept from a member; the node says no body then.
    let somebody = matches!(f.get(&5), Some(Value::Text(t)) if t.as_str() == "souls:somebody");
    Wait {
        name: text(2),
        words: text(3),
        tested: match f.get(&4) {
            Some(Value::Uint(n)) => Some(*n),
            None => None,
            other => panic!("field 4: {other:?}"),
        },
        body: if somebody { None } else { id(5) },
        thing: id(6),
        loose: f.get(&7) == Some(&Value::Uint(1)),
    }
}

/// #9545: what every wait in `w`'s log, in its event and as its node keeps it, says of the body in its way (field 5),
/// once none of them has `body` in a field or in its words.
fn waits_without(w: &Seeded, body: Id) -> Vec<Value> {
    let words = replica::world_model::show(body);
    let clean = |f: &BTreeMap<u64, Value>| {
        assert!(!f.values().any(|v| *v == body.to_value()), "named: {f:?}");
        assert!(!wait_of(f).words.contains(&words), "in the words: {f:?}");
    };
    let mut who = Vec::new();
    for e in logged_all(w).iter().flat_map(|p| p.effects.iter()) {
        for v in e.events.iter().flatten() {
            if v.name.as_str() == "souls:member-waiting" {
                clean(&v.fields);
                who.extend(v.fields.get(&5).cloned());
            }
        }
        let Body::Changes(changes) = &e.body else {
            continue;
        };
        for c in changes {
            if let Change::Set {
                field: F_MEMBER_WAIT,
                to: Value::Map(f),
                ..
            } = &c.change
            {
                clean(f);
                assert_eq!(f.get(&5), None, "a body on the node: {f:?}");
            }
        }
    }
    who
}

pub(super) fn waits(tag: &str, blocked_by: Option<(Blocker, Way)>) -> Way {
    use std::fs;
    let blocker = blocked_by.map(|b| b.0);
    let pallet_end = tag == "member-wait-pallet-end";
    let other_end = tag == "member-wait-other-end" || pallet_end;
    let search = tag == "shade-wait-search";
    let changed_walk = tag == "member-wait-search";
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    // The deck, or the timber shade: which place is left open, and how many of the plan's first places its part rests on.
    let shade = tag.starts_with("shade-");
    // The body stands where the part itself goes.
    let occupied = tag.contains("-occupied");
    let (file, hash, label, under) = if shade {
        (
            "carpentry/shade_site.json",
            "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
            if occupied { "bent_a" } else { "cloth" },
            if occupied { 0 } else { 4 },
        )
    } else {
        (
            "construction/deck_single.json",
            "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
            "joist_1_1",
            6,
        )
    };
    let plan = pinned(&kinds.join(file), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let target = number(slots, label);
    let entries = d.join("entries");
    fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for entry in fs::read_dir(kinds.join(group)).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "json") {
                fs::copy(entry.path(), entries.join(entry.file_name())).unwrap();
            }
        }
    }
    fs::write(entries.join("yard_block.json"), BLOCK).unwrap();
    fs::write(entries.join("yard_post.json"), POST).unwrap();
    fs::write(entries.join("yard_wall.json"), WALL).unwrap();
    fs::write(entries.join("yard_stone.json"), STONE).unwrap();
    fs::copy(kinds.join("food/apple.json"), entries.join("apple.json")).unwrap();
    fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        6,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let refused = tag.contains("-refused");
    if refused {
        short_soul(&w, 5);
    }
    let socket = d.join("s");
    // A crew that finds no place aside (#9242) holds on.
    let holds_on = refused && (tag.ends_with("-leave") || tag.ends_with("-held"));
    let no_aside = [("WORLDD_TEST_NO_ASIDE", "1")];
    let server = serve_clocked_env(&w, &socket, if holds_on { &no_aside } else { &[] });
    server.line("listening ", 120);

    let point = |dx, dz| Vec3::new(x * 1000 + dx, 0, z * 1000 + dz);
    let mut opener = Hand::new(&socket, &w, w.souls[4]);
    opener.walk_to(w.ground, point(-10_000_000, -7_500_000));
    assert_eq!(socket_end(&mut opener.s).kind, 1);
    let mut crew = [0, 1, 2, 3].map(|n| Hand::new(&socket, &w, w.souls[n]));
    let (_, rules) = served_copy(&w);
    let ground = |kind, dx, dz| on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
    // The places its part rests on are filled; its stock lies beside them.
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (i, (_, slot)) in slots.iter().take(under).enumerate() {
        let mut op = ground(slot_kind(slot), 0, 0);
        let Op::Place {
            name, parent, at, ..
        } = &mut op
        else {
            unreachable!()
        };
        *name = i as u64 + 2;
        *parent = Ref::New(1);
        at.slot = Some(i as u64 + 1);
        at.position = Vec3::ZERO;
        at.support = Support::Slot;
        ops.push(op);
    }
    // Every other place that stock could fill is filled as well, so one place is open. With a second one ready the
    // build takes the part there as soon as this place is passed over, which is a case of its own.
    let open = slot_kind(&slots.iter().find(|v| v.0 == label).unwrap().1);
    // #8717 part 3: the joist's place at the far end is left open as well, or the shade's second bent, which stands
    // only while its crew holds it.
    let two = tag.ends_with("-lift-held") && !shade;
    let next = (occupied || two || tag.ends_with("-next"))
        .then(|| number(slots, if shade { "bent_b" } else { "joist_1_5" }));
    for (i, (_, slot)) in slots.iter().enumerate() {
        if i as u64 + 1 == target || Some(i as u64 + 1) == next || slot_kind(slot) != open {
            continue;
        }
        let mut op = ground(slot_kind(slot), 0, 0);
        let Op::Place {
            name, parent, at, ..
        } = &mut op
        else {
            unreachable!()
        };
        *name = 100 + i as u64;
        *parent = Ref::New(1);
        at.slot = Some(i as u64 + 1);
        at.position = Vec3::ZERO;
        at.support = Support::Slot;
        ops.push(op);
    }
    let rows = staging(slots, &root, !shade);
    let (_, dx, dz, yaw) = rows.iter().find(|row| row.0 == label).unwrap();
    // #9257: the member over the part is shut in: the part lies where the site is clear about it.
    let shut = tag.ends_with("-shut");
    let joist_z = if shut { -6_000 } else { 1_178 };
    let mut joist = ground(
        open,
        if shade { 3_500 } else { *dx },
        if shade { *dz } else { joist_z },
    );
    let Op::Place { name, at, .. } = &mut joist else {
        unreachable!()
    };
    *name = target + 1;
    at.orientation = Quat::from_yaw_mdeg(*yaw).unwrap();
    // Another such part, on the other side of the site.
    let other = two.then(|| {
        let mut other = joist.clone();
        let Op::Place { name, at, .. } = &mut other else {
            unreachable!()
        };
        *name = target + 3;
        at.position = Vec3::new((x + *dx) * 1000, 0, z * 1000 - 3_400_000);
        other
    });
    ops.push(joist);
    ops.extend(other);
    // A wall along each of the four lines from the member that a place beside it is looked for on, from past the part.
    let walls = [
        (4_500, 440, 0),
        (-4_500, 440, 0),
        (0, 4_000, 90_000),
        (0, -3_800, 90_000),
    ];
    for (i, (wx, wz, yaw)) in walls.into_iter().enumerate().filter(|_| shut) {
        let mut wall = ground("yard:wall", *dx + wx, joist_z + wz);
        let Op::Place { name, at, .. } = &mut wall else {
            unreachable!()
        };
        *name = 200 + i as u64;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(wall);
    }
    // The thing, a metre by 1.2 m, its nearer face 150 mm from the carrier's way: clear of the part, which slides along
    // that way, and nearer than a body's radius. The body, 520 mm from it: clear of the part, within a body's room.
    // On the shade the thing is a post under the open place, taller than it: the part's way in ends in it from any side.
    let beside = blocked_by.map(|(b, way)| {
        if occupied {
            return point(-850_000, -1_500_000);
        }
        if b == Blocker::Pickup {
            // Its feet 150 mm off the part's long axis.
            return match shade {
                true => point(3_500_000, *dz * 1000 + 150_000),
                false => point(*dx * 1000, joist_z * 1000 + 150_000),
            };
        }
        if shade {
            return point(0, 0);
        }
        way.beside(match b {
            Blocker::Thing | Blocker::Fixed => 750_000,
            Blocker::Body
            | Blocker::Approach
            | Blocker::Taken
            | Blocker::Pickup
            | Blocker::Lift => 520_000,
        })
    });
    eprintln!("{tag}: {blocked_by:?} beside {beside:?}");
    if let (Some(b @ (Blocker::Thing | Blocker::Fixed)), Some(at)) = (blocker, beside) {
        let kind = match b {
            Blocker::Fixed if shade => "yard:post",
            Blocker::Fixed => "yard:block",
            _ => "mars:pallet_crates",
        };
        let mut thing = ground(kind, (at.x - x * 1000) / 1000, (at.z - z * 1000) / 1000);
        let Op::Place { name, .. } = &mut thing else {
            unreachable!()
        };
        *name = target + 2;
        ops.push(thing);
        // The same obstruction on the other side shuts the second feed too. Removing
        // the first must suffice for the crew to finish while this one stays.
        if !shade && !other_end {
            let mut other = ground(kind, (x * 1000 - at.x) / 1000, (at.z - z * 1000) / 1000);
            let Op::Place { name, .. } = &mut other else {
                unreachable!()
            };
            *name = target + 3;
            ops.push(other);
            if changed_walk {
                let mut third = ground("yard:block", 0, -3_600);
                let Op::Place { name, .. } = &mut third else {
                    unreachable!()
                };
                *name = target + 4;
                ops.push(third);
            }
        }
    }
    // What the member who stays holds: within its reach where it will stand, on the side away from the crew's way.
    let holds = tag.ends_with("-member-stays");
    if let (true, Some(at)) = (holds, beside) {
        let (dx, dz) = ((at.x - x * 1000) / 1000, (at.z - z * 1000) / 1000);
        let mut apple = ground("eden:apple", dx, dz - 400);
        let Op::Place { name, .. } = &mut apple else {
            unreachable!()
        };
        *name = target + 2;
        ops.push(apple);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let stock = ids[&(target + 1)];
    let origin = matches!(blocker, Some(Blocker::Lift)).then(|| where_is(&w, stock));
    let thing =
        matches!(blocker, Some(Blocker::Thing | Blocker::Fixed)).then(|| ids[&(target + 2)]);

    // The two carriers at the stock's ends and two more members clear of the work.
    let stands = if shade {
        [
            point(2_500_000, 3_000_000),
            point(2_500_000, -3_000_000),
            point(4_500_000, 3_000_000),
            point(4_500_000, -3_000_000),
        ]
    } else if shut {
        // Each carrier on its own end's side, so neither asks the one over the part to let it by.
        [
            point(7_000_000, -7_500_000),
            point(2_500_000, -7_500_000),
            point(1_022_000, 850_000),
            point(-2_480_000, -850_000),
        ]
    } else {
        [
            point(959_500, 1_448_000),
            point(-959_500, -1_448_000),
            point(1_022_000, 850_000),
            point(-2_480_000, -850_000),
        ]
    };
    for (hand, at) in crew.iter_mut().zip(stands) {
        hand.walk_to(w.ground, at);
    }
    for hand in &mut crew {
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "ordinary starting walk: {got:?}");
    }
    let bodies = crew.each_ref().map(|hand| body_of(&w, hand.soul));
    for (body, at) in bodies.into_iter().zip(stands) {
        assert!(flat(body_at(&w, body), at) <= sim::orders::ARRIVED);
    }
    // An actor that has nothing to do with the build: the opener walks up and down for as long as the build waits.
    let far = [
        point(-10_000_000, -7_500_000),
        point(-10_000_000, -4_500_000),
    ];
    let opener_body = body_of(&w, opener.soul);

    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = opener.act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    let mut cursor = logged_all(&w).len();
    // `off` µm to the side of the loose part's long axis, by its middle.
    let over_part = |off: i64| match shade {
        // Between two of the cloth's four carriers.
        true => point(3_500_000 + off, *dz * 1000 + 700_000),
        false => point(*dx * 1000, 1_178_000 + off),
    };
    // The body in the way is no member: a sixth Soul walks there before anyone joins.
    // `-member`: the last of the build's own, before it joins.
    // The shade's cloth takes all four, so there it is a fifth.
    let own = tag.contains("-pickup-member") && !shade;
    let mut stranger_hand = Hand::new(&socket, &w, w.souls[5]);
    if own {
        std::mem::swap(&mut stranger_hand, &mut crew[3]);
    }
    let stranger_at = match (blocker, beside) {
        (Some(Blocker::Body | Blocker::Pickup), Some(at)) => at,
        // Where the crew's second carrier would come to stand with the part lifted.
        (Some(Blocker::Approach | Blocker::Taken), _) => point(1_020_000, -850_000),
        (Some(Blocker::Lift), _) => over_part(if shade { 2_450_000 } else { 1_150_000 }),
        // Clear of the crew's way, and near enough to come under the held part before the ten seconds are up.
        _ if refused && shade => point(5_500_000, 0),
        _ if refused => point(2_400_000, 2_600_000),
        _ => point(-10_000_000, -2_000_000),
    };
    stranger_hand.walk_to(w.ground, stranger_at);
    let got = socket_end(&mut stranger_hand.s);
    assert_eq!(got.kind, 1, "the stranger's walk: {got:?}");
    let stranger = body_of(&w, stranger_hand.soul);
    assert!(flat(body_at(&w, stranger), stranger_at) <= sim::orders::ARRIVED);
    if holds {
        let apple = ids[&(target + 2)];
        let got = stranger_hand.act("eden:take", apple, BTreeMap::new());
        assert_eq!(got.kind, 1, "SETUP: {got:?}");
        assert_eq!(where_is(&w, apple).0, Some(stranger), "SETUP: in its hand");
    }
    let stood = body_at(&w, stranger);
    // #9545: its creator's mark makes it private to its own Soul.
    let kept = tag.ends_with("-kept");
    if kept {
        let mark = |field, to| Op::Set {
            node: Ref::Node(stranger),
            field,
            to,
        };
        let marks = [
            mark(replica::who_may::F_OWNER, stranger_hand.soul.to_value()),
            mark(replica::who_may::F_ACCESS, Value::Uint(2)),
        ];
        edit_more(&w, &socket, author, &marks);
        let (copy, _) = served_copy(&w);
        for hand in &crew {
            let private = replica::who_may::private_to(copy.tree(), stranger, hand.soul);
            assert!(private.is_some(), "SETUP: kept from the crew");
        }
    }
    // How the build's words name it.
    let named = if kept {
        "somebody".to_owned()
    } else {
        replica::world_model::show(stranger)
    };
    if own {
        std::mem::swap(&mut stranger_hand, &mut crew[3]);
    }
    let joiners = 4;
    for hand in crew.iter_mut().take(joiners) {
        hand.send("activity:join", parent, BTreeMap::new());
    }
    for hand in crew.iter_mut().take(joiners) {
        assert_eq!(socket_end(&mut hand.s).kind, 1);
    }
    let joined = |tree: &replica::tree::Tree| {
        let node = tree.node(tree.handle(parent).unwrap()).unwrap();
        replica::activity::Node::from_fields(node.fields())
            .unwrap()
            .members
    };
    assert_eq!(joined(served_copy(&w).0.tree()).len(), joiners);
    // What a member's `look` reads: the field on the build's own node.
    let looked = |tree: &replica::tree::Tree| {
        let node = tree.node(tree.handle(parent).unwrap()).unwrap();
        match node.fields().get(&F_MEMBER_WAIT) {
            Some(Value::Map(f)) if f.is_empty() => None,
            Some(Value::Map(f)) => Some(wait_of(f)),
            None => None,
            other => panic!("the wait's field: {other:?}"),
        }
    };
    assert_eq!(looked(served_copy(&w).0.tree()), None);

    // #9356: once the crew carries its part, a creator lays a beam on the ground under it, across it, this far
    // from its middle, and a carrier asks to leave. The part cannot come straight down there.
    if let Some(off) = tag
        .strip_prefix("member-leave-offset-")
        .and_then(|s| s.parse::<i64>().ok())
    {
        use sim::activity::carry::grips;
        use worldd::engine::steps::pending_member_leave_answers;
        let start = world_tick(&w);
        let (child, held) = loop {
            pass(&w, Duration::from_millis(50));
            assert!(world_tick(&w) - start < 800, "{tag}: no carry");
            if let (Some(child), Some(_), _) = where_is(&w, stock)
                && let Some(h) = worldd::engine::holds_on(served_copy(&w).0.tree(), child)
                && h.phase == grips::CARRY
            {
                break (child, h);
            }
        };
        let mut beam = ground(open, *dx + off, joist_z);
        let Op::Place { at, name, .. } = &mut beam else {
            unreachable!()
        };
        *name = 1;
        at.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
        edit_more(&w, &socket, author, &[beam]);
        let k = bodies.iter().position(|b| held.of(*b).is_some()).unwrap();
        let asked = world_tick(&w);
        crew[k].send("activity:leave", parent, BTreeMap::new());
        let mut notices = Vec::new();
        let mut down = None;
        let mut out = None;
        for tick in 1..=1200 {
            pass(&w, Duration::from_millis(50));
            let (snap, _) = served_copy(&w);
            let t = snap.tree();
            let pending = pending_member_leave_answers(t);
            let place = place_in(t, w.ground, stock);
            let said = looked(t).map(|v| v.name);
            if notices.last() != Some(&said) {
                eprintln!("{tag}: t{tick} kept leaves {} says {said:?}", pending.len());
                notices.push(said);
            }
            if place.0 == Some(child) {
                assert!(down.is_none(), "{tag}: t{tick} taken up again");
                let now = worldd::engine::holds_on(t, child).unwrap();
                assert_eq!(now.holds, held.holds, "{tag}: t{tick}");
                for h in &now.holds {
                    let on = sim::slots::hands::on_load(t, h.body).unwrap();
                    assert_eq!(
                        (on.activity, on.load, on.hands),
                        (child, stock, h.needs()),
                        "{tag}: t{tick}"
                    );
                }
                assert!(
                    joined(t).iter().any(|m| m.body == bodies[k]),
                    "{tag}: t{tick}"
                );
            } else if down.is_none() {
                eprintln!(
                    "{tag}: t{tick} the part left the hands: on the ground {}, slot {:?}, at {:?}",
                    place.0 == Some(w.ground),
                    place.1,
                    place.2
                );
                down = Some(tick);
            }
            if out.is_none() && !joined(t).iter().any(|m| m.body == bodies[k]) {
                eprintln!("{tag}: t{tick} the leaver is out");
                out = Some(tick);
            }
            if down.is_some() && out.is_some() && pending.is_empty() {
                break;
            }
        }
        eprintln!(
            "{tag}: asked at tick {asked}; part out of the hands after {down:?} ticks, leaver out after {out:?}"
        );
        // No rest under the part and no step the build can take: a minute on, the leave still waits, with every
        // hand where it was (checked at each tick above) and a reason said.
        assert_eq!((down, out), (None, None), "{tag}");
        assert!(
            notices.last().is_some_and(|said| said.is_some()),
            "{tag}: {notices:?}"
        );
        return NOWHERE;
    }

    if blocker == Some(Blocker::Pickup) && (own || shade) && !holds {
        if shade {
            stranger_hand.send("activity:join", parent, BTreeMap::new());
            assert_eq!(socket_end(&mut stranger_hand.s).kind, 1);
            std::mem::swap(&mut stranger_hand, &mut crew[3]);
        }
        let asked = crew[3].sequence;
        let from = world_tick(&w);
        let seated = || in_slot(served_copy(&w).0.tree(), site, target) == Some(stock);
        let mut past = None;
        while !seated() && past.is_none() && world_since(&w, from) < Duration::from_secs(90) {
            pass(&w, Duration::from_millis(250));
            past = said_on(&w, parent).filter(|s| s.words.contains("is passed over until"));
        }
        let (end, took) = (body_at(&w, stranger), world_since(&w, from));
        let said = said_on(&w, parent);
        println!(
            "#9257 {tag}: seated {}, {took:?}, {stood:?} to {end:?}, said {said:?}",
            seated()
        );
        if shut {
            let past = past.unwrap_or_else(|| panic!("{tag}: the place is passed over: {said:?}"));
            let show = replica::world_model::show;
            let words = format!("{} stands where {} ", show(stranger), show(stock));
            assert!(past.words.contains(&words), "{tag}: {past:?}");
            assert_eq!(end, stood, "{tag}: it had nowhere to go");
            assert_eq!(where_is(&w, stock).0, Some(w.ground), "{tag}: not taken up");
            return blocked_by.expect("a blocked build").1;
        }
        assert!(seated(), "{tag}: the only part is seated: {said:?}");
        assert!(flat(end, stood) > 100_000, "{tag}: it walked off: {end:?}");
        assert_eq!(crew[3].sequence, asked, "{tag}: by no command of its own");
        return blocked_by.expect("a blocked build").1;
    }
    if blocker == Some(Blocker::Pickup) {
        let rests = || where_is(&w, stock).0 == Some(w.ground);
        let from = world_tick(&w);
        let said = loop {
            let said = said_on(&w, parent);
            if let Some(said) = said.clone().filter(|s| s.name == "member.part-blocked") {
                break said;
            }
            assert!(
                world_since(&w, from) < Duration::from_secs(10),
                "{tag}: said within 10 s: {said:?}, the part at rest: {}",
                rests()
            );
            pass(&w, Duration::from_millis(250));
        };
        let show = replica::world_model::show;
        let words = format!("{named} stands where {} would be lifted from", show(stock));
        assert!(said.words.starts_with(&words), "{tag}: {said:?}");
        if kept {
            waits_without(&w, stranger);
        }
        // Once it was asked aside (#11082) the same words go on to say so.
        let same = |now: &Wait| {
            let of = |s: &Wait| (s.name.clone(), s.tested, s.body, s.thing);
            of(now) == of(&said) && now.words.starts_with(&said.words)
        };
        for _ in 0..40 {
            pass(&w, Duration::from_millis(250));
            assert!(rests(), "{tag}: not taken up under the body");
            let now = said_on(&w, parent);
            assert!(now.as_ref().is_some_and(same), "{tag}: {now:?}");
        }
        assert_eq!(body_at(&w, stranger), stood, "{tag}: the body is not moved");
        if own {
            std::mem::swap(&mut stranger_hand, &mut crew[3]);
            let got = stranger_hand.act("activity:leave", parent, BTreeMap::new());
            assert_eq!(got.kind, 1, "{tag}: {got:?}");
        }
        stranger_hand.walk_to(w.ground, point(-10_000_000, -2_000_000));
        seated_in(&w, parent, stock, (site, target), tag);
        return blocked_by.expect("a blocked build").1;
    }

    if blocker == Some(Blocker::Lift) {
        let other = ids.get(&(target + 3)).copied();
        let goes_by = tag.ends_with("-goes-by");
        let begun = logged_all(&w).len();
        let from = world_tick(&w);
        // Each word of a track on its way: its part, and whom it names.
        let said = |phase: &str| {
            let mut out: Vec<(i64, Id, Option<Id>)> = Vec::new();
            for p in &logged_all(&w)[begun..] {
                for e in &p.effects {
                    for v in e.events.iter().flatten() {
                        if v.name.as_str() == "souls:carry-track"
                            && matches!(&v.fields[&3], Value::Text(t) if t.as_str() == phase)
                        {
                            let id = |k: u64| v.fields.get(&k).map(|v| read_id(v).unwrap());
                            out.push((e.envelope.at, id(2).unwrap(), id(7)));
                        }
                    }
                }
            }
            out
        };
        // It sets out as the last carrier comes near its end of the part, so it is over the part, still walking, when the
        // lift begins. One that stands there before is seen as the part is chosen, and none can walk into a lift.
        let (last, end, near) = match shade {
            true => (bodies[2], point(2_100_000, -700_000), 1_400_000),
            false => (bodies[1], point(*dx * 1000 - 1_082_000, 1_178_000), 900_000),
        };
        while flat(body_at(&w, last), end) > near {
            assert!(world_since(&w, from) < Duration::from_secs(20), "{tag}");
            pass(&w, Duration::from_millis(50));
        }
        // Across the part's middle line, so it is over it for a third of a second and more before it stands.
        stranger_hand.walk_to(w.ground, over_part(if shade { 150_000 } else { -200_000 }));
        while said("souls:lift-waiting").is_empty() {
            assert!(
                world_since(&w, from) < Duration::from_secs(20),
                "{tag}: {} lifts, crew {:?}, the other {:?}",
                said("souls:lift").len(),
                bodies.map(|b| body_at(&w, b)),
                body_at(&w, stranger)
            );
            pass(&w, Duration::from_millis(50));
        }
        let first = worked_on(&w, site)[0];
        let (held_at, part, by) = said("souls:lift-waiting")[0];
        assert_eq!((part, by), (stock, Some(stranger)), "{tag}: who holds it");
        let from = world_tick(&w);
        let since = || world_since(&w, from);
        let names = |s: &Wait| s.name == "member.lift-held" && s.body == Some(stranger);
        while !said_on(&w, parent).is_some_and(|s| names(&s)) {
            let now = said_on(&w, parent);
            assert!(since() < Duration::from_secs(10), "{tag}: {now:?}");
            pass(&w, Duration::from_millis(250));
        }
        let stands = body_at(&w, stranger);
        eprintln!("{tag}: held at {held_at} by one at {stands:?}");
        let off = point(-10_000_000, -2_000_000);
        if goes_by {
            pass(&w, Duration::from_secs(2));
            stranger_hand.walk_to(w.ground, off);
            seated_in(&w, parent, stock, (site, first), tag);
            assert_eq!(said("souls:lift").len(), 1, "{tag}: one lift");
            assert_eq!(said("souls:set-down"), [], "{tag}: never set down");
            let waits = waits_since(&w, begun, parent);
            let over = waits.iter().any(|(_, s)| s.words.starts_with("place "));
            assert!(!over, "{tag}: {waits:?}");
            return NOWHERE;
        }
        let pickup = where_is(&w, stock);
        let child = pickup.0.unwrap();
        assert_ne!(child, w.ground);
        let initial = worldd::engine::holds_on(served_copy(&w).0.tree(), child).unwrap();
        let until_clear = || {
            let copy = served_copy(&w).0;
            let t = copy.tree();
            assert_eq!(worldd::engine::holds_on(t, child).as_ref(), Some(&initial));
            for h in &initial.holds {
                assert!(
                    sim::slots::hands::on_load(t, h.body).is_some_and(|g| g.activity == child
                        && g.load == stock
                        && g.hands == h.needs())
                );
            }
            assert_eq!(where_is(&w, stock), pickup);
        };
        let who = replica::world_model::show(stranger);
        let over = format!("place {first} is passed over until {who} has moved");
        let passed = |s: &Wait| names(s) && s.words.starts_with(&over);
        let clears = tag.contains("-clears-");
        let mut departure = None;
        let at_limit = tag.contains("-at-limit-");
        let later = tag.contains("-depart-");
        let ask_at = if at_limit { 59_950_000 } else { 62_000_000 };
        if clears {
            pass(&w, Duration::from_millis(59750) - since());
            until_clear();
            stranger_hand.walk_to(w.ground, over_part(1150000));
            pass(&w, Duration::from_millis(200));
            let gap = || (body_at(&w, stranger).z - over_part(0).z).abs() - 19000;
            assert!(gap() < 280000);
            pass(&w, Duration::from_millis(50));
            assert!(gap() >= 280000);
            pass(&w, Duration::from_millis(200));
        }
        let released = |start, live: &[sim::activity::carry::grips::Hold]| {
            let mut transfers = Vec::new();
            let mut releases = Vec::new();
            for e in logged_all(&w)
                .into_iter()
                .flat_map(|p| p.effects)
                .filter(|e| e.envelope.at >= start)
            {
                if let Body::Transfer(replica::effects::TransferRec::Leave { node, pose, .. }) =
                    &e.body
                    && *node == stock
                    && pose.frame.node == w.ground
                {
                    transfers.push(e.envelope.at);
                }
                for v in e.events.iter().flatten() {
                    if v.name.as_str() == "souls:carry-grips" && v.fields[&1] == child.to_value() {
                        let h =
                            sim::activity::carry::grips::Holds::read(&Value::Map(v.fields.clone()))
                                .unwrap();
                        if h.phase == sim::activity::carry::grips::RELEASED {
                            assert_eq!(h.holds, live);
                            releases.push(e.envelope.at);
                        }
                    }
                }
            }
            assert_eq!(transfers.len(), 1);
            assert_eq!(releases, transfers);
            eprintln!("{tag} transfer at {} us", transfers[0]);
        };
        if tag.contains("-retire-") {
            if shade {
                pass(&w, Duration::from_secs(60) - since());
                stranger_hand.walk_to(w.ground, off);
            }
            while said("souls:set-down").is_empty() {
                assert!(since() < Duration::from_secs(65));
                pass(&w, Duration::from_millis(50));
            }
            let start = said("souls:set-down")[0].0;
            let mut live = initial.holds.clone();
            loop {
                let gone = live[0].body;
                let hand = &mut crew[bodies.iter().position(|b| *b == gone).unwrap()];
                hand.send_to(answers::LEAVE, None, BTreeMap::new());
                assert_eq!(socket_end(&mut hand.s).kind, 1);
                let world = served_copy(&w).0;
                assert!(world.tree().handle(gone).is_none());
                if live.len() == 1 {
                    break;
                }
                live.remove(0);
                let held = worldd::engine::holds_on(world.tree(), child).unwrap();
                assert_eq!(held.holds, live);
                assert_eq!(held.phase, sim::activity::carry::grips::LIFT);
                assert_eq!(where_is(&w, stock), pickup);
                if !shade {
                    break;
                }
            }
            pass(&w, Duration::from_secs(1));
            assert_eq!(Some(where_is(&w, stock)), origin);
            released(start, &live);
            return NOWHERE;
        }
        // Keep the single-place shade blocked for another twelve seconds.
        let held_until = if shade { 73 } else { 65 };
        // #11082: one who says nothing is led off some seconds after the minute, and the part goes down then. So once its
        // place is passed over this one says that it stays, but for the one who joins.
        let mut silent = !tag.contains("-joins-");
        while !clears && since() < Duration::from_secs(held_until) {
            until_clear();
            let now = said_on(&w, parent);
            assert!(
                now.as_ref().is_some_and(|s| s.body == Some(stranger)),
                "{tag}: named: {now:?}"
            );
            if silent
                && waits_since(&w, begun, parent)
                    .iter()
                    .any(|(_, s)| passed(s))
            {
                says_it_stays(&mut stranger_hand, parent, tag);
                silent = false;
            }
            if (at_limit || later) && departure.is_none() && since().as_micros() >= ask_at {
                let k = bodies
                    .iter()
                    .position(|x| *x == initial.holds[0].body)
                    .unwrap();
                crew[k].send("activity:leave", parent, BTreeMap::new());
                departure = Some(k);
                eprintln!(
                    "{tag} sent {:?} tick {} held_at {}",
                    since(),
                    world_tick(&w),
                    held_at
                );
            }
            pass(
                &w,
                Duration::from_millis(if at_limit && since() >= Duration::from_secs(59) {
                    50
                } else {
                    250
                }),
            );
        }
        if !clears {
            until_clear();
            assert_eq!(body_at(&w, stranger), stands, "{tag}: no forced movement");
            assert!(said("souls:set-down").is_empty());
        }
        let waits = waits_since(&w, begun, parent);
        let skips = waits.iter().filter(|(_, s)| passed(s)).collect::<Vec<_>>();
        assert_eq!(skips.len(), 1, "{waits:?}");
        let after = skips[0].0 - held_at;
        assert!((59_000_000..=62_000_000).contains(&after), "{after}");
        let away = tag.contains("-away-");
        if away || tag.contains("-removed-") {
            let gone = initial.holds[0].body;
            let remaining = &initial.holds[1..];
            let hand = &mut crew[bodies.iter().position(|x| *x == gone).unwrap()];
            let stood = body_at(&w, gone);
            // Keep the gateway connected so only this member goes.
            let mut gateway = away.then(|| connect_socket(&socket));
            if let Some(gw) = gateway.as_mut() {
                let rows = w
                    .souls
                    .iter()
                    .map(|id| {
                        let scope = replica::encode::to_hex(&id.scope().0);
                        (format!("soul-{scope}-{}", id.counter()), *id != hand.soul)
                    })
                    .collect::<Vec<_>>();
                let frame = worldd::away::frame(&rows, true);
                gw.write_all(&u32::try_from(frame.len()).unwrap().to_be_bytes())
                    .unwrap();
                gw.write_all(&frame).unwrap();
                // Presence can be drained after the first batch. Give
                // the gateway its real two minutes on the world clock.
                for _ in 0..15 {
                    pass(&w, Duration::from_secs(10));
                    if tree_members(&w, child) == Some(remaining.len()) {
                        break;
                    }
                }
                assert_eq!(body_at(&w, gone), stood);
            } else {
                hand.send_to(answers::LEAVE, None, BTreeMap::new());
                assert_eq!(socket_end(&mut hand.s).kind, 1);
            }
            let check = || {
                let copy = served_copy(&w).0;
                let t = copy.tree();
                assert_eq!(t.handle(gone).is_some(), away);
                assert!(sim::slots::hands::on_load(t, gone).is_none());
                let held = worldd::engine::holds_on(t, child).unwrap();
                assert_eq!(held.phase, sim::activity::carry::grips::LIFT);
                assert_eq!(held.holds, remaining);
                for h in remaining {
                    assert!(
                        sim::slots::hands::on_load(t, h.body).is_some_and(|g| g.activity == child
                            && g.load == stock
                            && g.hands == h.needs())
                    );
                }
                assert_eq!(where_is(&w, stock), pickup);
                assert!(said("souls:set-down").is_empty());
            };
            check();
            pass(&w, Duration::from_secs(2));
            check();
            assert_eq!(body_at(&w, stranger), stands);
            stranger_hand.walk_to(w.ground, off);
            if away {
                pass(&w, Duration::from_secs(3));
                check();
                assert_eq!(body_at(&w, gone), stood);
                assert_ne!(body_at(&w, stranger), stands);
                hand.walk_to(w.ground, point(-10_000_000, -6_000_000));
            }
            for _ in 0..120 {
                pass(&w, Duration::from_millis(50));
                if where_is(&w, stock).0 == Some(w.ground) {
                    break;
                }
            }
            assert_eq!(Some(where_is(&w, stock)), origin);
            released(held_at, remaining);
            replayed_after_retire(&w, &served_copy(&w).0, (!away).then_some(gone));
            return NOWHERE;
        }
        if tag.contains("-restart-") {
            let tick = world_tick(&w);
            let soul = stranger_hand.soul;
            let sequence = stranger_hand.sequence;
            drop((opener, crew, stranger_hand, server));
            CLOCKS.lock().unwrap().remove(&w.dir);
            CLOCKED.lock().unwrap().remove(&socket);
            let mut world = Follow::stopped(&w);
            let mut resumed = super::deck_kinds::member_part::restart_on_time(&w, tick);
            resumed.line("listening ", 120);
            let mut stranger_hand = Hand::new(&w.dir.with_file_name("r"), &w, soul);
            stranger_hand
                .s
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            stranger_hand.sequence = sequence;
            // The check of the way down answers when it answers; until the stranger goes, the part stays in the crew's hands.
            world.until(&w, "said who stands in the way down", |t, p| {
                assert_eq!(place_in(t, w.ground, stock), pickup);
                waits_in(p, parent)
                    .any(|(_, s)| s.body == Some(stranger) && s.name == replica::edit::BURIES)
            });
            pass(&w, Duration::from_secs(2));
            until_clear();
            assert_eq!(body_at(&w, stranger), stands);
            assert!(
                said_on(&w, parent)
                    .is_some_and(|s| s.body == Some(stranger) && s.name == replica::edit::BURIES)
            );
            stranger_hand.walk_to(w.ground, off);
            // The part's first move is its return. The build picks it up again within moments, so what held at the
            // return is read from the part of the log that made it.
            let mut fell = None;
            world.until(&w, "came down", |t, _| {
                let now = place_in(t, w.ground, stock);
                fell = (now != pickup).then_some(now);
                fell.is_some()
            });
            assert_eq!(fell, origin);
            assert_ne!(body_at(&w, stranger), stands);
            assert!(
                worldd::engine::holds_on(world.copy.tree(), child)
                    .is_none_or(|h| h.phase == sim::activity::carry::grips::RELEASED)
            );
            resumed.child.kill().unwrap();
            resumed.child.wait().unwrap();
            return NOWHERE;
        }
        let joins = tag.contains("-joins-");
        if joins {
            let got = stranger_hand.act("activity:join", parent, BTreeMap::new());
            assert_eq!(got.kind, 1, "{got:?}");
        } else if !clears {
            stranger_hand.walk_to(w.ground, off);
        }
        let asked = stranger_hand.sequence;
        let rests = || where_is(&w, stock).0 == Some(w.ground);
        while !rests() {
            assert!(
                since() < Duration::from_secs(80),
                "{tag}: not down {:?}",
                said_on(&w, parent)
            );
            pass(&w, Duration::from_millis(50));
        }
        eprintln!(
            "{tag} down after {:?}, passed over after {after} us",
            since()
        );
        assert_eq!(Some(where_is(&w, stock)), origin);
        assert_ne!(body_at(&w, stranger), stands);
        assert_eq!(stranger_hand.sequence, asked);
        if joins {
            return NOWHERE;
        }
        assert_eq!(said("souls:lift-cancelled").len(), 1);
        assert_eq!(said("souls:set-down").len(), 1);
        if clears {
            assert!(since() <= Duration::from_secs(61));
        }
        replayed_state(&w, &served_copy(&w).0);
        if let Some(k) = departure {
            pass(&w, Duration::from_secs(3));
            crew[k]
                .s
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let answer = socket_end(&mut crew[k].s);
            assert_eq!(answer.kind, 1);
            let hand = &crew[k];
            let actor = Value::Map(BTreeMap::from([
                (1, Value::Uint(1)),
                (2, hand.soul.to_value()),
            ]));
            let key = Value::Bytes(encode(&actor).unwrap());
            let final_replies = logged_all(&w)
                .iter()
                .flat_map(|p| match p.rest.get(&answers::ANSWERED) {
                    Some(Value::Array(rows)) => rows.as_slice(),
                    _ => &[],
                })
                .filter_map(|row| {
                    let Value::Map(row) = row else {
                        return None;
                    };
                    if row.get(&1) != Some(&key) || row.get(&2) != Some(&Value::Uint(hand.sequence))
                    {
                        return None;
                    }
                    let Value::Bytes(frame) = row.get(&4)? else {
                        panic!("missing reply")
                    };
                    (!answers::is_progress(frame)).then_some(())
                })
                .count();
            assert_eq!(final_replies, 1);
            return NOWHERE;
        }
        if let (Some(other), Some(next)) = (other, next) {
            let second = if first == target { next } else { target };
            seated_in(&w, parent, other, (site, second), tag);
        }
        seated_in(&w, parent, stock, (site, first), tag);
        return NOWHERE;
    }

    let mut feet = bodies.map(|id| body_at(&w, id));
    let pallet = pallet_end.then(|| where_is(&w, thing.unwrap()));
    let mut detour_samples = 0;
    let mut fit_from: Option<[Vec3; 4]> = None;
    let mut said: Vec<Wait> = Vec::new();
    let mut blocked: Option<Wait> = None;
    let mut blocked_at = 0;
    let mut blocked_on = 0;
    let mut cleared = false;
    let mut fitted = false;
    let mut walked = 0usize;
    let mut left = false;
    let mut away = false;
    let mut lifted_at = None;
    let mut search_notice = None;
    let mut changed = false;
    let mut progress = None;
    let mut advanced = 0;
    let mut longest = 0;
    // The clear run records both carriers at the selected slot.
    let remaining_distance = |feet: [Vec3; 4]| {
        let way = blocked_by
            .expect("the same slot with both approaches blocked")
            .1;
        let middle = |a: Vec3, b: Vec3| Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2);
        flat(middle(feet[0], feet[1]), middle(way.to, way.other))
    };
    let mut seen: BTreeMap<(String, bool), usize> = BTreeMap::new();
    let mut remaining = 60_000u64;
    while remaining > 0 {
        pass(&w, Duration::from_millis(250));
        remaining = remaining.saturating_sub(250);
        let rows = logged_all(&w);
        for part in &rows[cursor..] {
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(i) = bodies.iter().position(|body| *body == id) {
                        feet[i] = p.position;
                        if let Some((_, _, at)) = pallet
                            && i < 2
                            && lifted_at.is_some()
                        {
                            let dx = ((p.position.x - at.x).abs() - 500_000).max(0);
                            let dz = ((p.position.z - at.z).abs() - 600_000).max(0);
                            assert!(
                                flat(Vec3::ZERO, Vec3::new(dx, 0, dz)) >= 280_000,
                                "carrier {i} at {:?}",
                                p.position
                            );
                            detour_samples += 1;
                        }
                    }
                }
            }
            if changed_walk
                && blocked.is_none()
                && let Some((last, distance)) = progress
                && let Some(Value::Uint(tick)) = part.rest.get(&answers::TICK)
            {
                // Only a new quarter metre toward the same slot counts. Stopping,
                // changing the request or walking back and forth buys no time.
                let now = i64::try_from(*tick).unwrap();
                let left = remaining_distance(feet);
                if distance - left >= 250_000 {
                    advanced += distance - left;
                    longest = longest.max(now - last);
                    progress = Some((now, left));
                }
            }
            for e in &part.effects {
                for (n, event) in e.events.iter().flatten().enumerate() {
                    let f = &event.fields;
                    if lifted_at.is_some() {
                        let on = e.envelope.node == parent;
                        *seen
                            .entry((event.name.as_str().to_owned(), on))
                            .or_default() += 1;
                    }
                    match event.name.as_str() {
                        "souls:member-waiting" if e.envelope.node != parent => {
                            eprintln!(
                                "{tag}: a wait on another node at {}: {:?}",
                                e.envelope.at,
                                wait_of(f)
                            );
                        }
                        "souls:member-waiting" if e.envelope.node == parent => {
                            assert_eq!(read_id(&f[&1]).unwrap(), parent);
                            let wait = wait_of(f);
                            // The same record is written on the build's node in the same effect.
                            let Body::Changes(changes) = &e.body else {
                                panic!("a wait's effect")
                            };
                            let kept = event.changes.iter().find_map(|k| {
                                match &changes[*k as usize].change {
                                    Change::Set {
                                        node,
                                        field: F_MEMBER_WAIT,
                                        to: Value::Map(to),
                                        ..
                                    } if *node == parent => Some(to.clone()),
                                    _ => None,
                                }
                            });
                            let kept =
                                kept.unwrap_or_else(|| panic!("event {n} keeps no field: {e:?}"));
                            if wait.name.is_empty() {
                                assert!(kept.is_empty(), "{kept:?}");
                                cleared |= blocked.is_some();
                            } else {
                                assert_eq!(wait_of(&kept), wait);
                            }
                            eprintln!("{tag}: wait at {}: {wait:?}", e.envelope.at);
                            if wait.name == "member.checking-room" {
                                assert_eq!(kept.len(), 2);
                                assert_eq!(
                                    wait.words,
                                    "The crew is checking where it can stand to fit the part."
                                );
                                if shade && blocker == Some(Blocker::Fixed) && !away {
                                    assert!(blocked.is_none());
                                    assert!(search_notice.replace(e.envelope.at).is_none());
                                    assert!(
                                        e.envelope.at / TICK_US
                                            - lifted_at.expect("a lifted cloth")
                                            <= 200
                                    );
                                }
                            }
                            // Only the dedicated restart case stops at the provisional notice.
                            // Begin each refusal clock when the actual answer is recorded.
                            if !wait.name.is_empty()
                                && (search || wait.name != "member.checking-room")
                                && wait.name != "member.crew-missing"
                                && blocked.is_none()
                            {
                                blocked = Some(wait.clone());
                                blocked_at = world_tick(&w);
                                blocked_on = e.envelope.at;
                            }
                            said.push(wait);
                        }
                        "souls:carry-track" if read_id(&f[&2]).unwrap() == stock => {
                            if let Value::Text(phase) = &f[&3] {
                                eprintln!(
                                    "{tag}: track at {}: {} feet {:?} {:?}",
                                    e.envelope.at,
                                    phase.as_str(),
                                    feet[0],
                                    feet[1]
                                );
                                if phase.as_str() == "souls:fit" {
                                    fit_from.get_or_insert(feet);
                                }
                                if phase.as_str() == "souls:lifted" {
                                    lifted_at.get_or_insert(world_tick(&w));
                                    if changed_walk {
                                        progress.get_or_insert((
                                            e.envelope.at / TICK_US,
                                            remaining_distance(feet),
                                        ));
                                    }
                                }
                                fitted |= phase.as_str() == "souls:fitted";
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        cursor = rows.len();
        // The unrelated actor keeps walking: each walk it is given ends, whatever the build does.
        if flat(body_at(&w, opener_body), far[walked % 2]) <= sim::orders::ARRIVED {
            walked += 1;
            opener.walk_to(w.ground, far[walked % 2]);
        }
        if changed_walk && lifted_at.is_some() && !changed {
            edit_more(
                &w,
                &socket,
                author,
                &[Op::Remove {
                    node: Ref::Node(ids[&(target + 4)]),
                }],
            );
            changed = true;
        }
        if search && let Some(at) = lifted_at {
            if let Some(wait) = &blocked {
                assert_eq!(wait.name, "member.checking-room");
                assert_eq!(
                    wait.words,
                    "The crew is checking where it can stand to fit the part."
                );
                assert_eq!(
                    (wait.tested, wait.body, wait.thing, wait.loose),
                    (None, None, None, false)
                );
                assert!(world_tick(&w) - at <= 200);
                pass(&w, Duration::from_millis(500));
                assert_eq!(looked(served_copy(&w).0.tree()).as_ref(), Some(wait));
                let tick = world_tick(&w);
                drop((crew, opener, stranger_hand, server));
                assert_eq!(
                    waits_since(&w, 0, parent)
                        .iter()
                        .filter(|(_, v)| v.name == wait.name)
                        .count(),
                    1
                );
                CLOCKS.lock().unwrap().remove(&w.dir);
                CLOCKED.lock().unwrap().remove(&socket);
                let mut world = Follow::stopped(&w);
                let server = super::deck_kinds::member_part::restart_on_time(&w, tick);
                server.line("listening ", 120);
                let mut first = None;
                world.until(&w, "withdrew the old search notice", |_, p| {
                    first = waits_in(p, parent).next();
                    first.is_some()
                });
                let (now, first) = first.unwrap();
                assert!(first.name.is_empty(), "{first:?}");
                assert!(now / TICK_US <= tick + 2);
                assert!(looked(world.copy.tree()).is_none_or(|v| v.name != wait.name));
                return NOWHERE;
            }
            assert!(world_tick(&w) - at <= 200, "the first search has no notice");
        }
        if (blocker.is_none() || other_end) && fitted {
            break;
        }
        if matches!(blocker, Some(Blocker::Approach | Blocker::Taken))
            && blocked.is_none()
            && let Some(at) = lifted_at
        {
            remaining = remaining.max(250);
            assert!(
                world_since(&w, at) < Duration::from_secs(30),
                "{tag}: the part is lifted, 30 s on it is not seated and the build has said nothing: {seen:?}"
            );
        }
        if pallet_end {
            continue;
        }
        let Some(wait) = &blocked else { continue };
        let Some(blocker) = blocker else { continue };
        let waited = world_since(&w, blocked_at);
        if waited < Duration::from_secs(3) || (away && !fitted) {
            continue;
        }
        if fitted {
            break;
        }
        if left {
            if waited >= Duration::from_secs(8) {
                break;
            }
            continue;
        }
        // While it waits, the build's node says why, as the event did.
        let live = served_copy(&w).0;
        // The build's node names the body in the way, by its own words and as a fact, and never a carrier.
        let names_the_stranger = |wait: &Wait| {
            assert_eq!(looked(live.tree()).as_ref(), Some(wait), "{said:?}");
            assert_eq!(wait.name, "part.way-blocked", "{wait:?}");
            assert_eq!(wait.tested, Some(1), "tested against a body: {wait:?}");
            let who = (!kept).then_some(stranger);
            assert_eq!(wait.body, who, "the body in the way: {wait:?}");
            assert_eq!(wait.thing, None, "{wait:?}");
            assert!(
                wait.words.ends_with(&format!("needs room to pass {named}")),
                "{wait:?}"
            );
            if kept {
                let somebody = Value::Text(Name::new("souls:somebody").unwrap());
                let said = waits_without(&w, stranger);
                assert!(said.contains(&somebody), "somebody, not who: {said:?}");
            }
        };
        match blocker {
            Blocker::Thing => {
                assert_eq!(looked(live.tree()).as_ref(), Some(wait), "{said:?}");
                assert_eq!(wait.name, "part.out-of-reach", "{wait:?}");
                assert!(wait.words.contains("not fed from here"), "{wait:?}");
                assert_eq!(wait.tested, Some(0), "tested against what rests: {wait:?}");
                assert_eq!((wait.body, wait.thing), (None, thing), "{wait:?}");
                if tag.ends_with("-taken") {
                    assert!(wait.loose, "a thing that can be carried away: {wait:?}");
                    let it = replica::world_model::show(thing.unwrap());
                    let passed =
                        passed_over_in(&w, parent, stock, &mut || world_since(&w, blocked_at), tag);
                    assert!(
                        passed
                            .words
                            .contains(&format!("is passed over until {it} is moved")),
                        "{passed:?}"
                    );
                    assert!(passed.words.ends_with(&wait.words), "{passed:?}");
                    assert_eq!(
                        (
                            &passed.name,
                            passed.tested,
                            passed.body,
                            passed.thing,
                            passed.loose
                        ),
                        (&wait.name, Some(0), None, thing, true)
                    );
                    // While the thing stands the part is not taken up again.
                    for _ in 0..20 {
                        pass(&w, Duration::from_millis(250));
                        assert_eq!(
                            where_is(&w, stock).0,
                            Some(w.ground),
                            "{tag}: taken up again"
                        );
                    }
                    // The thing is taken away.
                    edit_more(
                        &w,
                        &socket,
                        author,
                        &[Op::Remove {
                            node: Ref::Node(thing.unwrap()),
                        }],
                    );
                    seated_in(&w, parent, stock, (site, target), tag);
                    return blocked_by.expect("a blocked build").1;
                }
                if tag.ends_with("-leave") {
                    for hand in crew.iter_mut() {
                        hand.send("activity:leave", parent, BTreeMap::new());
                    }
                    // The build's node while it is still in the world: its members, and the wait it says.
                    let build = || {
                        let live = served_copy(&w).0;
                        let tree = live.tree();
                        tree.handle(parent)
                            .map(|_| (joined(tree).len(), looked(tree)))
                    };
                    let from = world_tick(&w);
                    while build().is_some_and(|(members, _)| members > 0) {
                        assert!(
                            world_since(&w, from) < Duration::from_secs(60),
                            "{tag}: every member left within a minute: {:?}",
                            build()
                        );
                        pass(&w, Duration::from_millis(250));
                    }
                    pass(&w, Duration::from_millis(500));
                    // No member is left: the build is gone from the world, or its node says no wait.
                    let after = build();
                    eprintln!("{tag}: after the last member left: {after:?}");
                    assert!(
                        after.as_ref().is_none_or(|(_, wait)| wait.is_none()),
                        "{after:?}"
                    );
                    return blocked_by.expect("a blocked build").1;
                }
                // Leave is accepted during the wait: the third member, who holds nothing, is out at once.
                let got = crew[2].act("activity:leave", parent, BTreeMap::new());
                assert_eq!(got.kind, 1, "{got:?}");
                assert!(
                    !joined(served_copy(&w).0.tree())
                        .iter()
                        .any(|m| m.body == bodies[2])
                );
                left = true;
            }
            Blocker::Body => {
                assert_eq!(looked(live.tree()).as_ref(), Some(wait), "{said:?}");
                let name = if occupied {
                    "site.occupied"
                } else {
                    "part.way-blocked"
                };
                assert_eq!(wait.name, name, "{wait:?}");
                assert_eq!(wait.tested, Some(1), "tested against a body: {wait:?}");
                assert_eq!(wait.body, Some(stranger), "the body in the way: {wait:?}");
                assert_eq!(wait.thing, None, "{wait:?}");
                assert!(
                    !bodies[..2].contains(&wait.body.unwrap()),
                    "never the carrier who would have walked"
                );
                let it = replica::world_model::show(stranger);
                let part = replica::world_model::show(stock);
                assert!(
                    if occupied {
                        let there = format!("{it} stands where {part} would be");
                        wait.words.starts_with(&there)
                    } else {
                        wait.words.ends_with(&format!("needs room to pass {it}"))
                    },
                    "{wait:?}"
                );
                if occupied {
                    // The place is passed over a minute from the first refusal, and the held part goes on to the other.
                    let over = format!("place {target} is passed over until {it} has moved");
                    let from = world_tick(&w);
                    while !(waits_since(&w, cursor, parent).iter())
                        .any(|(_, s)| s.words.starts_with(&over))
                    {
                        let now = said_on(&w, parent);
                        assert!(world_since(&w, from) < Duration::from_secs(80), "{now:?}");
                        pass(&w, Duration::from_millis(250));
                    }
                    says_it_stays(&mut stranger_hand, parent, tag);
                    seated_in(&w, parent, stock, (site, next.expect("open")), tag);
                    let said = waits_since(&w, cursor, parent);
                    let (at, over) = said
                        .iter()
                        .find(|(_, s)| s.words.starts_with(&over))
                        .unwrap_or_else(|| panic!("{tag}: passed over: {said:?}"));
                    let after = at - blocked_on;
                    eprintln!("{tag}: passed over {after} us after the refusal");
                    assert!((60_000_000..80_000_000).contains(&after), "{after}");
                    assert_eq!((over.tested, over.body), (Some(1), Some(stranger)));
                    let live = served_copy(&w).0;
                    assert_eq!(in_slot(live.tree(), site, target), None);
                    assert_eq!(body_at(&w, stranger), stood, "the body was not moved");
                    replayed_state(&w, &live);
                    return blocked_by.expect("a blocked build").1;
                }
                if tag.ends_with("-member-idle") {
                    let got = stranger_hand.act("activity:join", parent, BTreeMap::new());
                    assert_eq!(got.kind, 1, "{got:?}");
                    let asked = stranger_hand.sequence;
                    seated_in(&w, parent, stock, (site, target), tag);
                    let off = flat(body_at(&w, stranger), stood);
                    eprintln!("{tag}: the member walked {} mm off", off / 1000);
                    assert!(off > 0, "{tag}: it was walked off");
                    assert_eq!(stranger_hand.sequence, asked, "with no command of its own");
                    let said = waits_since(&w, cursor, parent);
                    let over = said
                        .iter()
                        .find(|(_, s)| s.words.contains("is passed over"));
                    assert_eq!(over, None, "{tag}: the place is not passed over");
                    replayed_state(&w, &served_copy(&w).0);
                    return blocked_by.expect("a blocked build").1;
                }
                if tag.ends_with("-member-stays") {
                    let got = stranger_hand.act("activity:join", parent, BTreeMap::new());
                    assert_eq!(got.kind, 1, "{got:?}");
                    let passed =
                        passed_over_in(&w, parent, stock, &mut || world_since(&w, blocked_at), tag);
                    assert!(
                        passed
                            .words
                            .contains("is passed over until a minute has passed"),
                        "{passed:?}"
                    );
                    assert_eq!((passed.tested, passed.body), (Some(1), Some(stranger)));
                    let from = world_tick(&w);
                    while where_is(&w, stock).0 == Some(w.ground) {
                        assert_eq!(body_at(&w, stranger), stood, "it stays where it stood");
                        assert!(
                            world_since(&w, from) < Duration::from_secs(90),
                            "{tag}: taken up again a minute on: {:?}",
                            said_on(&w, parent)
                        );
                        pass(&w, Duration::from_millis(250));
                    }
                    let after = world_since(&w, from);
                    eprintln!("{tag}: taken up again {after:?} after it was passed over");
                    assert!(after >= Duration::from_secs(50), "{after:?}");
                    return blocked_by.expect("a blocked build").1;
                }
                if tag.ends_with("-stays") {
                    let passed =
                        passed_over_in(&w, parent, stock, &mut || world_since(&w, blocked_at), tag);
                    assert!(
                        passed
                            .words
                            .contains(&format!("is passed over until {it} has moved")),
                        "{passed:?}"
                    );
                    assert!(passed.words.contains(&wait.words), "{passed:?}");
                    assert_eq!(
                        (&passed.name, passed.tested, passed.body, passed.thing),
                        (&wait.name, Some(1), Some(stranger), None)
                    );
                    // Nothing moved the body, and the part is not taken up again while it stands there.
                    says_it_stays(&mut stranger_hand, parent, tag);
                    for _ in 0..20 {
                        pass(&w, Duration::from_millis(250));
                        assert_eq!(
                            where_is(&w, stock).0,
                            Some(w.ground),
                            "{tag}: taken up again"
                        );
                    }
                    assert_eq!(body_at(&w, stranger), stood, "the body was not moved");
                    // Its own Soul walks it off.
                    stranger_hand.walk_to(w.ground, point(-10_000_000, -2_000_000));
                    assert_eq!(socket_end(&mut stranger_hand.s).kind, 1);
                    seated_in(&w, parent, stock, (site, target), tag);
                    return blocked_by.expect("a blocked build").1;
                }
                // Leave is accepted during this wait too: the third member, who holds nothing, is out at once.
                let got = crew[2].act("activity:leave", parent, BTreeMap::new());
                assert_eq!(got.kind, 1, "{got:?}");
                assert!(
                    !joined(served_copy(&w).0.tree())
                        .iter()
                        .any(|m| m.body == bodies[2])
                );
                // The body in the way walks off by its own Soul's command; nothing else moved it.
                assert_eq!(body_at(&w, stranger), stood);
                stranger_hand.walk_to(w.ground, point(-10_000_000, -2_000_000));
                assert_eq!(socket_end(&mut stranger_hand.s).kind, 1);
                away = true;
            }
            Blocker::Fixed => {
                assert_eq!(looked(live.tree()).as_ref(), Some(wait), "{said:?}");
                // Which refusal it got: the feed's, for the walk beside the part, with the thing and "cannot be
                // carried away".
                assert_eq!(wait.name, "part.out-of-reach", "{wait:?}");
                if changed_walk {
                    let (last, _) = progress.expect("the crew lifted its joist");
                    longest = longest.max(blocked_on / TICK_US - last);
                    eprintln!("{tag}: advanced {advanced} µm, longest interval {longest} ticks");
                    assert!(changed && advanced >= 500_000);
                    assert!(longest <= 200);
                    assert!(said.iter().all(|w| w.name != "member.checking-room"));
                }
                if shade {
                    let notice = search_notice.expect("the search was explained before it ended");
                    assert!(notice < blocked_on);
                    assert!(
                        said.windows(2)
                            .any(|pair| pair[0].name == "member.checking-room" && pair[1] == *wait),
                        "{said:?}"
                    );
                    // The post is where the cloth goes: named as that, wherever its crew stands.
                    let it = replica::world_model::show(thing.unwrap());
                    let there = format!("{it} is where it goes; ");
                    assert!(wait.words.starts_with(&there), "{wait:?}");
                } else {
                    assert!(wait.words.contains("part.unheld"), "{wait:?}");
                }
                assert_eq!(wait.tested, Some(0), "{wait:?}");
                assert_eq!((wait.body, wait.thing, wait.loose), (None, thing, false));
                assert_ne!(where_is(&w, stock).0, Some(w.ground), "the crew holds it");
                let passed_over =
                    || looked(served_copy(&w).0.tree()).filter(|w| w.words.starts_with("place "));
                let member = |n: usize| {
                    joined(served_copy(&w).0.tree())
                        .iter()
                        .any(|m| m.body == bodies[n])
                };
                if let Some(next) = next {
                    seated_in(&w, parent, stock, (site, next), tag);
                    let said = waits_since(&w, cursor, parent);
                    assert!(
                        said.iter().any(|(_, s)| s
                            .words
                            .starts_with(&format!("place {target} is passed over"))),
                        "{tag}: the first place was passed over: {said:?}"
                    );
                    let live = served_copy(&w).0;
                    assert_eq!(
                        in_slot(live.tree(), site, target),
                        None,
                        "the first place is left"
                    );
                    assert_eq!(
                        where_is(&w, thing.unwrap()).0,
                        Some(w.ground),
                        "the thing is where it was"
                    );
                    return blocked_by.expect("a blocked build").1;
                }
                if !refused && tag.ends_with("-leave") {
                    // A carrier asks to leave in the wait, before the ten seconds are up: its own safe step sets the
                    // part down, the count stops and the place is not passed over.
                    assert!(waited < Duration::from_secs(8), "{waited:?}");
                    crew[0].send("activity:leave", parent, BTreeMap::new());
                    let from = world_tick(&w);
                    while where_is(&w, stock).0 != Some(w.ground) || member(0) {
                        assert_eq!(passed_over(), None, "{tag}: not passed over");
                        assert!(
                            world_since(&w, from) < Duration::from_secs(30),
                            "{tag}: the leaver sets the part down and is out: {:?}, member {}",
                            where_is(&w, stock),
                            member(0)
                        );
                        pass(&w, Duration::from_millis(250));
                    }
                    assert_eq!(passed_over(), None, "{tag}: not passed over");
                    eprintln!(
                        "{tag}: down and out {:?} after the leave was asked",
                        world_since(&w, from)
                    );
                    return blocked_by.expect("a blocked build").1;
                }
                if tag.ends_with("-leave-late") {
                    // A carrier asks to leave as the world's set-down begins: no second one is asked, the leave is
                    // answered when the load rests, and the place is passed over as decided. With three members the
                    // build then waits for a fourth, so what it said is read as it goes.
                    let mut decided = passed_over();
                    while decided.is_none() {
                        assert!(
                            world_since(&w, blocked_at) < Duration::from_secs(25),
                            "{tag}: the world's set-down begins: {:?}",
                            looked(served_copy(&w).0.tree())
                        );
                        pass(&w, Duration::from_millis(100));
                        decided = passed_over();
                    }
                    let held = where_is(&w, stock).0 != Some(w.ground);
                    assert!(held, "{tag}: the part is on its way down");
                    crew[0].send("activity:leave", parent, BTreeMap::new());
                    let from = world_tick(&w);
                    while where_is(&w, stock).0 != Some(w.ground) || member(0) || decided.is_none()
                    {
                        decided = decided.or_else(&passed_over);
                        assert!(
                            world_since(&w, from) < Duration::from_secs(30),
                            "{tag}: the part rests, the leaver is out, the place is passed over: {:?}, member {}, {:?}",
                            where_is(&w, stock),
                            member(0),
                            looked(served_copy(&w).0.tree())
                        );
                        pass(&w, Duration::from_millis(250));
                    }
                    eprintln!(
                        "{tag}: asked while the part was {}; at rest and out {:?} later; said {decided:?}",
                        if held { "still held" } else { "already down" },
                        world_since(&w, from)
                    );
                    return blocked_by.expect("a blocked build").1;
                }
                if refused {
                    // A body not of the crew comes to stand between its carriers, 250 mm to the side of the part that
                    // the thing is not on: less than a body's radius, so the part would come down on it.
                    let (f, k) = (body_at(&w, bodies[0]), body_at(&w, bodies[1]));
                    let (x, z) = ((f.x + k.x) / 2, (f.z + k.z) / 2);
                    let idle = tag.ends_with("-idle");
                    if idle {
                        let got = stranger_hand.act("activity:join", parent, BTreeMap::new());
                        assert_eq!(got.kind, 1, "{got:?}");
                    }
                    let tips = tag.ends_with("-tips");
                    if tips {
                        // Nobody comes: a stone is laid under the part, 350 mm from its middle toward one carrier.
                        let (dx, dz) = (x / 1000 - testworld::SITE_X, z / 1000 - testworld::YARD_Z);
                        let mut stone = match (k.x - f.x).abs() > (k.z - f.z).abs() {
                            true => ground("yard:stone", dx + 350, dz),
                            false => ground("yard:stone", dx, dz + 350),
                        };
                        let Op::Place { name, .. } = &mut stone else {
                            unreachable!()
                        };
                        *name = 1;
                        edit_more(&w, &socket, author, &[stone]);
                    } else {
                        let off = 250_000 * (z - beside.expect("the thing's place").z).signum();
                        stranger_hand.walk_to(w.ground, Vec3::new(x, 0, z + off));
                        let got = socket_end(&mut stranger_hand.s);
                        assert_eq!(got.kind, 1, "the stranger's walk: {got:?}");
                    }
                    assert!(
                        world_since(&w, blocked_at) < Duration::from_secs(9),
                        "it stands there before the ten seconds are up"
                    );
                    let stood = body_at(&w, stranger);
                    if idle {
                        assert_ne!(where_is(&w, stock).0, Some(w.ground), "the crew holds it");
                        let asked = stranger_hand.sequence;
                        let mut decided = None;
                        while where_is(&w, stock).0 != Some(w.ground) || decided.is_none() {
                            assert!(
                                world_since(&w, blocked_at) < Duration::from_secs(40),
                                "{tag}: the member goes and the part comes down: {:?}, {:?}, it stood at {stood:?} \
                                 and is at {:?}",
                                where_is(&w, stock),
                                looked(served_copy(&w).0.tree()),
                                body_at(&w, stranger)
                            );
                            pass(&w, Duration::from_millis(250));
                            decided = decided.or_else(&passed_over);
                        }
                        let off = flat(body_at(&w, stranger), stood);
                        eprintln!("{tag}: down; the member walked {} mm off", off / 1000);
                        assert!(off > 0, "{tag}: it was walked off");
                        assert_eq!(stranger_hand.sequence, asked, "with no command of its own");
                        replayed_state(&w, &served_copy(&w).0);
                        return blocked_by.expect("a blocked build").1;
                    }
                    if tips || tag.ends_with("-stays") {
                        let mut decided = None;
                        while where_is(&w, stock).0 != Some(w.ground) || decided.is_none() {
                            let now = looked(served_copy(&w).0.tree());
                            let since = world_since(&w, blocked_at);
                            assert!(
                                since < Duration::from_secs(40),
                                "{tag}: never set down: {:?}, {now:?}",
                                where_is(&w, stock)
                            );
                            pass(&w, Duration::from_millis(250));
                            decided = decided.or_else(&passed_over);
                        }
                        let said = waits_since(&w, cursor, parent);
                        let aside = said.iter().find(|(_, s)| {
                            s.name == wait.name && s.words.ends_with("sets it down there")
                        });
                        let lies = where_is(&w, stock).2;
                        eprintln!(
                            "{tag}: down {:?} after its put was refused, {} mm from where it was held; said {aside:?}, \
                             then {decided:?}",
                            world_since(&w, blocked_at),
                            flat(lies, Vec3::new(x, 0, z)) / 1000
                        );
                        let words = &aside.unwrap_or_else(|| panic!("{said:?}")).1.words;
                        assert_eq!(words.contains("it would tip"), tips, "{words}");
                        assert_eq!(body_at(&w, stranger), stood, "the body was not moved");
                        assert_eq!(decided.unwrap().thing, thing, "passed over for the thing");
                        replayed_state(&w, &served_copy(&w).0);
                        return blocked_by.expect("a blocked build").1;
                    }
                    while world_since(&w, blocked_at) < Duration::from_secs(16) {
                        pass(&w, Duration::from_millis(250));
                        assert_ne!(where_is(&w, stock).0, Some(w.ground), "the crew holds it");
                        assert_eq!(passed_over(), None, "{tag}: not passed over while held");
                    }
                    let it = replica::world_model::show(stranger);
                    let now = looked(served_copy(&w).0.tree()).expect("the build waits");
                    eprintln!("{tag}: the set-down is refused: {now:?}");
                    assert_eq!(now.name, replica::edit::BURIES, "{now:?}");
                    assert!(now.words.contains(&it), "{now:?}");
                    // The refusal names the body in its words; nothing states what a set-down was tested against.
                    assert_eq!((now.tested, now.body, now.thing), (None, None, None));
                    let said = waits_since(&w, cursor, parent);
                    assert_eq!(
                        said.iter().filter(|(_, w)| *w == now).count(),
                        1,
                        "said once, not on every pass: {said:?}"
                    );
                    assert_eq!(body_at(&w, stranger), stood, "the body was not moved");
                    let leaver = tag.ends_with("-leave");
                    let private = tag.ends_with("-private-leave");
                    if private {
                        edit_more(
                            &w,
                            &socket,
                            author,
                            &[Op::Set {
                                node: Ref::Node(site),
                                field: replica::who_may::F_ACCESS,
                                to: Value::Uint(2),
                            }],
                        );
                        assert!(
                            replica::who_may::private_to(
                                served_copy(&w).0.tree(),
                                parent,
                                crew[0].soul
                            )
                            .is_some()
                        );
                    }
                    let notice = |from: usize, fresh: bool| {
                        let child = where_is(&w, stock).0.unwrap();
                        let log = logged_all(&w);
                        let events = || {
                            log[from..]
                                .iter()
                                .flat_map(|p| p.effects.iter())
                                .filter(|e| e.envelope.node == child)
                                .flat_map(|e| e.events.iter().flatten())
                        };
                        let original = events()
                            .filter(|e| e.name.as_str() == "souls:set-down-waiting")
                            .collect::<Vec<_>>();
                        let current = events()
                            .filter(|e| {
                                e.name.as_str() == "souls:member-waiting"
                                    && e.fields.get(&2)
                                        == Some(&Value::Bytes(b"member.leave-held".to_vec()))
                            })
                            .collect::<Vec<_>>();
                        if fresh {
                            assert!(original.is_empty(), "unchanged blockers are not repeated");
                            assert_eq!(current.len(), 1);
                            // #9545: it says whose leave waits.
                            assert_eq!(current[0].fields.len(), 4);
                            let leaving = Value::Array(vec![bodies[0].to_value()]);
                            assert_eq!(current[0].fields.get(&9), Some(&leaving));
                            assert_eq!(current[0].fields.get(&3),Some(&Value::Bytes(b"someone is under the load. Clear the ground below so the crew can put it down".to_vec())));
                        } else {
                            assert!(current.is_empty());
                            assert_eq!(original.len(), 1);
                            assert_eq!(
                                original[0].fields.get(&3),
                                Some(&Value::Bytes(replica::edit::BURIES.as_bytes().to_vec()))
                            );
                            assert_eq!(
                                original[0].fields.get(&5),
                                Some(&Value::Array(vec![stranger.to_value()]))
                            );
                        }
                        eprintln!(
                            "{tag}: blocker notices {} fresh explanations {}",
                            original.len(),
                            current.len()
                        );
                    };
                    let repeated = tag.ends_with("-stopped-leave") || private;
                    if repeated {
                        use worldd::engine::{holds_on, steps::pending_member_leave_answers};
                        let child = where_is(&w, stock).0.unwrap();
                        let held = || holds_on(served_copy(&w).0.tree(), child).unwrap();
                        let hands = held();
                        assert_eq!(hands.load, stock);
                        assert!(hands.of(bodies[0]).is_some() && hands.of(bodies[1]).is_some());
                        let pending = || pending_member_leave_answers(served_copy(&w).0.tree());
                        let attempts: &[bool] = if private { &[true] } else { &[false, true] };
                        for (attempt, &cancel) in attempts.iter().enumerate() {
                            let before = logged_all(&w).len();
                            let start = world_tick(&w);
                            let limit = start + if cancel { 300 } else { 240 };
                            leave_wire(&mut crew[0], parent, limit * TICK_US, false);
                            pass(&w, Duration::from_millis(50));
                            crew[0]
                                .s
                                .set_read_timeout(Some(Duration::from_secs(5)))
                                .unwrap();
                            assert_eq!(
                                socket_read(&mut crew[0].s).kind,
                                3,
                                "wait reported on acceptance"
                            );
                            pass(&w, Duration::from_secs(10));
                            assert_eq!(
                                socket_read(&mut crew[0].s).kind,
                                3,
                                "same leave still waiting"
                            );
                            pass(&w, Duration::from_millis(1900));
                            let [waiting]: [_; 1] = pending().try_into().unwrap();
                            assert_eq!(waiting.request.sequence, crew[0].sequence);
                            assert_eq!(waiting.request.expiry, limit * TICK_US);
                            assert_eq!(held(), hands);
                            assert_eq!(world_tick(&w), start + 239);
                            notice(before, attempt > 0);
                            if cancel {
                                leave_wire(&mut crew[0], parent, limit * TICK_US, true);
                            }
                            pass(&w, Duration::from_millis(50));
                            let mut answers = vec![socket_end(&mut crew[0].s)];
                            if cancel {
                                answers.push(socket_end(&mut crew[0].s));
                                answers.sort_by_key(|got| got.kind);
                                assert_eq!(answers.remove(0).kind, 1, "cancel accepted");
                            }
                            let end = answers.pop().unwrap();
                            assert_eq!(end.kind, 2, "{end:?}");
                            assert_eq!(
                                end.reason,
                                if cancel {
                                    answers::STOPPED
                                } else {
                                    "intent.expired"
                                }
                            );
                            // The refusal at expiry says what is still true of the one who asked.
                            assert!(
                                cancel || end.detail.contains("still hold its part"),
                                "{end:?}"
                            );
                            assert_eq!(world_tick(&w), start + 240);
                            assert!(pending().is_empty());
                            assert!(member(0) && member(1));
                            assert_eq!(held(), hands);
                            assert_eq!(where_is(&w, stock).0, Some(child));
                            assert_eq!(body_at(&w, stranger), stood);
                            eprintln!(
                                "{tag} {} at tick {} with both hands retained",
                                end.reason,
                                world_tick(&w)
                            );
                        }
                    }
                    if leaver {
                        let before = logged_all(&w).len();
                        crew[0].send("activity:leave", parent, BTreeMap::new());
                        pass(&w, Duration::from_secs(2));
                        notice(before, repeated);
                        assert!(member(0), "its leave waits");
                        assert_ne!(where_is(&w, stock).0, Some(w.ground), "the crew holds it");
                    }
                    if private {
                        use worldd::engine::steps::pending_member_leave_answers;
                        let pending = || pending_member_leave_answers(served_copy(&w).0.tree());
                        let [leave]: [_; 1] = pending().try_into().unwrap();
                        assert_eq!(leave.request.target, Some(Target::Node(parent)));
                        assert_eq!(leave.request.actor, Actor::Soul(crew[0].soul));
                        assert_eq!(leave.body, bodies[0]);
                        let bytes = encode(&leave.request.to_value()).unwrap();
                        let tick = world_tick(&w);
                        let seq = stranger_hand.sequence;
                        drop((opener, crew, stranger_hand, server));
                        CLOCKS.lock().unwrap().remove(&w.dir);
                        CLOCKED.lock().unwrap().remove(&socket);
                        let restarted = super::deck_kinds::member_part::restart_on_time(&w, tick);
                        restarted.line("listening ", 120);
                        let socket = w.dir.with_file_name("r");
                        let mut actor = Hand::new(&socket, &w, w.souls[5]);
                        actor.sequence = seq;
                        let mut worker = Hand::new(&socket, &w, w.souls[0]);
                        let resend = |s: &mut UnixStream| {
                            s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                                .unwrap();
                            s.write_all(&bytes).unwrap();
                        };
                        resend(&mut worker.s);
                        pass(&w, Duration::from_secs(2));
                        assert_eq!(pending(), vec![leave.clone()]);
                        assert!(member(0));
                        assert_ne!(where_is(&w, stock).0, Some(w.ground));
                        assert_eq!(body_at(&w, stranger), stood);
                        let before = logged_all(&w).len();
                        actor.walk_to(w.ground, stranger_at);
                        assert_eq!(socket_end(&mut actor.s).kind, 1);
                        let got = socket_end(&mut worker.s);
                        assert_eq!(got.kind, 1, "{got:?}");
                        assert!(!member(0));
                        assert!(pending().is_empty());
                        resend(&mut worker.s);
                        let again = socket_end(&mut worker.s);
                        assert_eq!(again.kind, 1);
                        assert_eq!(again.entries, got.entries);
                        let log = logged_all(&w);
                        let first_move =
                            log[before..].iter().flat_map(|p| &p.effects).find_map(|e| {
                                match &e.body {
                                    Body::Transfer(replica::effects::TransferRec::Leave {
                                        node,
                                        pose,
                                        ..
                                    }) if *node == stock => Some(pose.frame.node),
                                    _ => None,
                                }
                            });
                        assert_eq!(first_move, Some(w.ground), "the joist is safely down");
                        let replies = log
                            .iter()
                            .filter_map(|p| p.rest.get(&answers::ANSWERED))
                            .filter_map(|v| match v {
                                Value::Array(rows) => Some(rows),
                                _ => None,
                            })
                            .flatten()
                            .filter(|v| {
                                let Value::Map(row) = v else { return false };
                                row.get(&3) == Some(&leave.intent.to_value())
                                    && matches!(row.get(&4), Some(Value::Bytes(b)) if !answers::is_progress(b))
                            })
                            .count();
                        assert_eq!(replies, 1, "a single final receipt after the restart");
                        return blocked_by.expect("blocked").1;
                    }
                    // The body walks off by its own Soul's command.
                    stranger_hand.walk_to(w.ground, stranger_at);
                    let from = world_tick(&w);
                    let mut decided = None;
                    while where_is(&w, stock).0 != Some(w.ground)
                        || (leaver && member(0))
                        || (!leaver && decided.is_none())
                    {
                        assert!(
                            world_since(&w, from) < Duration::from_secs(30),
                            "{tag}: the body goes and the part comes down: {:?}, {:?}",
                            where_is(&w, stock),
                            looked(served_copy(&w).0.tree())
                        );
                        pass(&w, Duration::from_millis(250));
                        decided = decided.or_else(&passed_over);
                    }
                    assert_eq!(decided.is_none(), leaver, "{tag}: {decided:?}");
                    if leaver {
                        let end = socket_end(&mut crew[0].s);
                        assert_eq!(end.kind, 1, "{tag} fresh request at rest: {end:?}");
                        assert!(
                            worldd::engine::steps::pending_member_leave_answers(
                                served_copy(&w).0.tree()
                            )
                            .is_empty()
                        );
                    }
                    eprintln!(
                        "{tag}: down {:?} after the body was sent off; said {decided:?}",
                        world_since(&w, from)
                    );
                    return blocked_by.expect("a blocked build").1;
                }
                if let Some((_, stage)) = tag.split_once("-restart-") {
                    let down = || where_is(&w, stock).0 == Some(w.ground);
                    while match stage {
                        "count" => false,
                        "lowering" => passed_over().is_none(),
                        _ => passed_over().is_none() || !down(),
                    } {
                        assert!(
                            world_since(&w, blocked_at) < Duration::from_secs(25),
                            "{tag}: the stage is reached: {:?}",
                            looked(served_copy(&w).0.tree())
                        );
                        pass(&w, Duration::from_millis(50));
                    }
                    // Which stage it was stopped at, as the stopped world's log has it.
                    let tick = world_tick(&w);
                    drop(server);
                    assert_eq!(
                        (passed_over().is_some(), down()),
                        match stage {
                            "count" => (false, false),
                            "lowering" => (true, false),
                            _ => (true, true),
                        },
                        "{tag}: stopped at its stage"
                    );
                    drop((crew, opener, stranger_hand));
                    let before = logged_all(&w).len();
                    CLOCKS.lock().unwrap().remove(&w.dir);
                    CLOCKED.lock().unwrap().remove(&socket);
                    let mut server = super::deck_kinds::member_part::restart_on_time(&w, tick);
                    server.line("listening ", 120);
                    // The same reason again, then one more count, the part down and the place passed over. What the
                    // node said before the restart proves nothing: only what the world has said since.
                    let start = Instant::now();
                    let (first, passed) = loop {
                        let said = waits_since(&w, before, parent);
                        let over = |w: &Wait| w.words.starts_with("place ");
                        let first = said.iter().find(|(_, s)| s.name == wait.name && !over(s));
                        let passed = said.iter().find(|(_, s)| over(s));
                        if let (Some(first), Some(passed)) = (first, passed)
                            && down()
                        {
                            break (first.clone(), passed.clone());
                        }
                        assert!(
                            start.elapsed() < Duration::from_secs(120),
                            "{tag}: passed over again after the restart: down {}, {said:?}",
                            down()
                        );
                        std::thread::sleep(Duration::from_millis(250));
                    };
                    let count = Duration::from_micros((passed.0 - first.0).try_into().unwrap());
                    eprintln!(
                        "{tag}: after the restart refused again, {count:?} later passed over: {:?}",
                        passed.1
                    );
                    assert!(count >= Duration::from_secs(10), "{count:?}");
                    assert!(count < Duration::from_secs(20), "one more count: {count:?}");
                    assert!(passed.1.words.ends_with(&first.1.words), "{passed:?}");
                    assert_eq!((passed.1.tested, passed.1.thing), (Some(0), thing));
                    // It goes on when the thing is gone, as without the restart.
                    edit_more(
                        &w,
                        &w.dir.with_file_name("r"),
                        author,
                        &[Op::Remove {
                            node: Ref::Node(thing.unwrap()),
                        }],
                    );
                    let start = Instant::now();
                    while in_slot(served_copy(&w).0.tree(), site, target) != Some(stock) {
                        assert!(
                            start.elapsed() < Duration::from_secs(120),
                            "{tag}: the part is seated once the thing is gone: {:?}, {:?}",
                            where_is(&w, stock),
                            looked(served_copy(&w).0.tree())
                        );
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    eprintln!("{tag}: seated {:?} after the thing went", start.elapsed());
                    server.child.kill().unwrap();
                    server.child.wait().unwrap();
                    let live = served_copy(&w).0;
                    assert_eq!(joined(live.tree()).len(), joiners, "no member lost or made");
                    replayed_state(&w, &live);
                    return blocked_by.expect("a blocked build").1;
                }
                // Ten seconds from the first refusal, and the lowering: the part rests on the ground and the build
                // says its place is passed over, with the same name and fact.
                let passed = loop {
                    pass(&w, Duration::from_millis(250));
                    let now = looked(served_copy(&w).0.tree());
                    let down = where_is(&w, stock).0 == Some(w.ground);
                    eprintln!(
                        "{tag}: {:?} on: part in {:?}, {:?}",
                        world_since(&w, blocked_at),
                        where_is(&w, stock).0,
                        now.as_ref().map(|w| (&w.name, w.words.len()))
                    );
                    if down
                        && let Some(now) = now.clone()
                        && now.words.starts_with("place ")
                    {
                        break now;
                    }
                    assert!(
                        world_since(&w, blocked_at) < Duration::from_secs(25),
                        "{tag}: the part is set down and its place passed over: down {down}, {now:?}"
                    );
                };
                let after = world_since(&w, blocked_at);
                eprintln!(
                    "{tag}: set down and passed over {after:?} after the refusal: {passed:?}"
                );
                assert!(after >= Duration::from_secs(10), "{after:?}");
                assert!(passed.words.contains("is passed over until"), "{passed:?}");
                assert!(passed.words.ends_with(&wait.words), "{passed:?}");
                assert_eq!(
                    (&passed.name, passed.tested, passed.thing, passed.loose),
                    (&wait.name, Some(0), thing, false)
                );
                // While the thing stands the part is not taken up again.
                for _ in 0..60 {
                    pass(&w, Duration::from_millis(250));
                    assert_eq!(
                        where_is(&w, stock).0,
                        Some(w.ground),
                        "{tag}: taken up again {:?} after the refusal: {:?}",
                        world_since(&w, blocked_at),
                        looked(served_copy(&w).0.tree())
                    );
                }
                assert_eq!(looked(served_copy(&w).0.tree()), Some(passed));
                // The creator takes the thing away: nothing else is told to the build.
                edit_more(
                    &w,
                    &socket,
                    author,
                    &[Op::Remove {
                        node: Ref::Node(thing.unwrap()),
                    }],
                );
                away = true;
            }
            Blocker::Taken => {
                names_the_stranger(wait);
                // Nothing moved it while it stood there.
                assert_eq!(body_at(&w, stranger), stood);
                let ends: Vec<String> = logged_all(&w)
                    .iter()
                    .flat_map(|p| p.effects.iter())
                    .flat_map(|e| {
                        e.events
                            .iter()
                            .flatten()
                            .filter(|ev| ev.name.as_str() == sim::host::restart::ORDER_ENDED)
                            .map(move |ev| {
                                format!(
                                    "{} at {}: {:?}",
                                    replica::world_model::show(e.envelope.node),
                                    e.envelope.at,
                                    ev.fields.get(&2)
                                )
                            })
                    })
                    .collect();
                eprintln!(
                    "{tag}: the body {} at {:?}, the crew {:?} at {:?}; orders ended {ends:?}",
                    replica::world_model::show(stranger),
                    stood,
                    bodies.map(replica::world_model::show),
                    bodies.map(|b| body_at(&w, b))
                );
                // On main this walk was refused `goal-unreachable`: the carrier crept on toward its place for good
                // and hemmed the body in.
                stranger_hand.walk_to(w.ground, point(-10_000_000, -2_000_000));
                let got = socket_end(&mut stranger_hand.s);
                let mut track: Vec<(i64, i64)> = Vec::new();
                for part in &logged_all(&w)[cursor..] {
                    if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                        for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                            if id == stranger {
                                track.push((p.position.x / 1000, p.position.z / 1000));
                            }
                        }
                    }
                }
                eprintln!(
                    "{tag}: the body on the carrier's place walks off by {track:?} mm: {got:?}"
                );
                assert_eq!(got.kind, 1, "{tag}: the body walks off: {got:?}");
                away = true;
            }
            Blocker::Pickup | Blocker::Lift => unreachable!("judged before the part is lifted"),
            Blocker::Approach => {
                names_the_stranger(wait);
                // The crew still holds its part, and nothing moved the body.
                assert_ne!(where_is(&w, stock).0, Some(w.ground), "the crew holds it");
                assert_eq!(body_at(&w, stranger), stood);
                // A carrier asks to leave: nothing more is asked of its crew, and the build stops saying that the
                // part's way is blocked.
                crew[1].send("activity:leave", parent, BTreeMap::new());
                let from = world_tick(&w);
                loop {
                    pass(&w, Duration::from_millis(250));
                    let now = looked(served_copy(&w).0.tree());
                    if now.as_ref().is_none_or(|w| w.name != "part.way-blocked") {
                        eprintln!("{tag}: after a carrier asked to leave: {now:?}");
                        break;
                    }
                    assert!(
                        world_since(&w, from) < Duration::from_secs(10),
                        "{tag}: a carrier asked to leave and the build still says {now:?}"
                    );
                }
                break;
            }
        }
    }
    assert!(
        walked >= 2,
        "the unrelated actor kept walking: {walked} walks"
    );
    let live = served_copy(&w).0;
    if let Some(at) = pallet {
        assert_eq!(where_is(&w, thing.unwrap()), at);
        assert!(detour_samples > 0 && !left);
    }
    if other_end {
        assert!(fitted && !away, "{said:?}");
        // The other end was open at once. A short search needs no progress notice.
        assert!(
            said.iter().all(|w| w.name != "member.checking-room"),
            "{said:?}"
        );
        assert_eq!(where_is(&w, thing.unwrap()).0, Some(w.ground));
    }
    let Some(blocker) = blocker.filter(|_| !other_end) else {
        // Nothing in the way: the build never waits for its way, and the part is seated.
        assert!(
            fitted,
            "{tag}: the part is seated with nothing in the way: {said:?}"
        );
        assert!(
            said.iter().all(|w| w.name != "part.way-blocked"),
            "{said:?}"
        );
        assert_eq!(in_slot(live.tree(), site, target), Some(stock));
        let from = fit_from.expect("the set-in began");
        let walker = usize::from(flat(from[1], feet[1]) > flat(from[0], feet[0]));
        let way = Way {
            from: from[walker],
            to: feet[walker],
            other: feet[1 - walker],
        };
        eprintln!("{tag}: carrier {walker} walked {way:?}");
        assert!(
            flat(way.from, way.to) >= if shade { 300_000 } else { 500_000 },
            "a walk beside the part: {way:?}"
        );
        replayed_state(&w, &live);
        return way;
    };
    let blocked =
        blocked.unwrap_or_else(|| panic!("{tag}: the put was never refused for its way: {said:?}"));
    eprintln!("{tag}: after the lift: {seen:?}");
    // Its members are told it wherever they stand (#9545), as well as reading the reason from the build's node.
    assert!(replica::activity::to_members("souls:member-waiting"));
    match blocker {
        Blocker::Thing => {
            assert!(left && !fitted);
            assert_eq!(looked(live.tree()), Some(blocked));
            assert_eq!(in_slot(live.tree(), site, target), None);
            // Nothing was moved to make room: the thing is where the creator put it.
            assert_eq!(where_is(&w, thing.unwrap()).0, Some(w.ground));
            replayed_state(&w, &live);
            // A restart with the field set. What the node says afterwards is what the world said after it started
            // again (the same reason, found again, or none): the world says one or the other within a minute.
            let asked = crew.each_ref().map(|h| h.sequence);
            drop((crew, opener, stranger_hand, server));
            CLOCKS.lock().unwrap().remove(&w.dir);
            CLOCKED.lock().unwrap().remove(&socket);
            let mut world = Follow::stopped(&w);
            let server = serve_with(&w, &d.join("r"), None);
            server.line("listening ", 120);
            let started = std::time::Instant::now();
            let mut again: Option<Option<Wait>> = None;
            let mut settled = 0;
            while settled < 8 {
                assert!(
                    started.elapsed() < Duration::from_secs(60),
                    "{tag}: a minute after the restart the wait was neither said again nor emptied: {:?}",
                    looked(served_copy(&w).0.tree())
                );
                std::thread::sleep(Duration::from_millis(250));
                world.step(&w, |_, part| {
                    for (_, wait) in waits_in(part, parent) {
                        again = Some((!wait.name.is_empty()).then_some(wait));
                    }
                    false
                });
                settled += usize::from(again.is_some());
            }
            eprintln!("{tag}: after the restart: {again:?}");
            assert_eq!(looked(world.copy.tree()), again.unwrap());
            // Then every member leaves. Once none is left, the build is gone from the world or its node says no wait.
            let mut hands = Vec::new();
            for (n, sequence) in asked.into_iter().enumerate() {
                let mut hand = Hand::new(&d.join("r"), &w, w.souls[n]);
                hand.sequence = sequence;
                hand.send("activity:leave", parent, BTreeMap::new());
                hands.push(hand);
            }
            let build = || {
                let live = served_copy(&w).0;
                let tree = live.tree();
                tree.handle(parent)
                    .map(|_| (joined(tree).len(), looked(tree)))
            };
            let from = std::time::Instant::now();
            while build().is_some_and(|(members, _)| members > 0) {
                assert!(
                    from.elapsed() < Duration::from_secs(90),
                    "{tag}: every member left: {:?}",
                    build()
                );
                std::thread::sleep(Duration::from_millis(250));
            }
            std::thread::sleep(Duration::from_millis(500));
            let after = build();
            eprintln!("{tag}: after the last member left: {after:?}");
            assert!(
                after.as_ref().is_none_or(|(_, wait)| wait.is_none()),
                "{after:?}"
            );
            return blocked_by.expect("a blocked build").1;
        }
        Blocker::Fixed => {
            assert!(away && fitted, "{said:?}");
            assert_eq!(in_slot(live.tree(), site, target), Some(stock));
        }
        Blocker::Taken => {
            // The carrier took its place again with no new command, and the build went on.
            assert!(away && fitted, "{said:?}");
            assert_eq!(in_slot(live.tree(), site, target), Some(stock));
        }
        Blocker::Pickup | Blocker::Lift => unreachable!("judged before the part is lifted"),
        Blocker::Approach => {
            assert!(!fitted);
            assert!(
                looked(live.tree()).is_none_or(|w| w.name != "part.way-blocked"),
                "{blocked:?}"
            );
        }
        Blocker::Body => {
            assert!(away && cleared && fitted, "{said:?}");
            // The field was emptied as the work went on (read with the event that said so, above). The build has
            // since gone on to its next place, and may wait there for stock: never again for this way.
            assert!(
                looked(live.tree()).is_none_or(|w| w.name != "part.way-blocked"),
                "{said:?}"
            );
            assert_eq!(in_slot(live.tree(), site, target), Some(stock));
        }
    }
    replayed_state(&w, &live);
    blocked_by.expect("a blocked build").1
}

/// #8717 part 2: waits until `stock` rests on the ground and `build`'s node says a place is passed over, and returns
/// that. `since` is the world time from the first refusal: a minute at least, and never much more.
fn passed_over_in(
    w: &Seeded,
    build: Id,
    stock: Id,
    since: &mut dyn FnMut() -> Duration,
    tag: &str,
) -> Wait {
    loop {
        pass(w, Duration::from_millis(250));
        let now = said_on(w, build);
        let down = where_is(w, stock).0 == Some(w.ground);
        if down
            && let Some(now) = now.clone()
            && now.words.starts_with("place ")
        {
            let after = since();
            eprintln!("{tag}: set down and passed over {after:?} after the refusal: {now:?}");
            assert!(after >= Duration::from_secs(60), "{tag}: {after:?}");
            return now;
        }
        assert!(
            since() < Duration::from_secs(80),
            "{tag}: set down and passed over within the minute: the part is in {:?}, {now:?}",
            where_is(w, stock)
        );
    }
}

/// #11082: the Soul of `hand` answers build `build`, which asked it aside, that it stays. One who says nothing is led off
/// after its minute.
pub(super) fn says_it_stays(hand: &mut Hand, build: Id, tag: &str) {
    let got = hand.act("activity:decline", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "{tag}: it says that it stays: {got:?}");
}

/// #8717 part 2: waits until `stock` is seated in `place` of `site`, within 90 s of world time.
fn seated_in(w: &Seeded, build: Id, stock: Id, (site, place): (Id, u64), tag: &str) {
    let from = world_tick(w);
    while in_slot(served_copy(w).0.tree(), site, place) != Some(stock) {
        assert!(
            world_since(w, from) < Duration::from_secs(90),
            "{tag}: seated in place {place}: {:?}, {:?}",
            where_is(w, stock),
            said_on(w, build)
        );
        pass(w, Duration::from_millis(250));
    }
    eprintln!(
        "{tag}: seated in place {place} {:?} on",
        world_since(w, from)
    );
}

/// A plan's build from nothing: every part loose beside its site, and four who joined, each by one join.
struct Building {
    w: Seeded,
    _server: Served,
    site: Id,
    parent: Id,
    socket: PathBuf,
    author: (Id, Actor),
    /// The Soul who opened the build and is no member of it.
    opener: Hand,
    _crew: [Hand; 4],
}

/// The Soul of `hand` stands at `to`, to the millimetre: a walk may end a few centimetres short of its goal, so it comes
/// again until it does. Where it stands.
fn stand_at(w: &Seeded, hand: &mut Hand, tag: &str, to: Vec3) -> Vec3 {
    let by = body_of(w, hand.soul);
    for n in 0..8 {
        hand.walk_to(w.ground, to);
        assert_eq!(socket_end(&mut hand.s).kind, 1);
        if flat(body_at(w, by), to) <= 1_000 {
            break;
        }
        let off = Vec3::new(to.x, to.y, to.z + (700 + 13 * n) * 1000);
        hand.walk_to(w.ground, off);
        assert_eq!(socket_end(&mut hand.s).kind, 1);
    }
    let stands = body_at(w, by);
    assert!(flat(stands, to) <= 1_000, "{tag}: {stands:?}");
    stands
}

/// The kind of loose thing `id`, and how it lies.
fn lying(live: &replica::apply::Replica, id: Id) -> (String, replica::tree::Place) {
    let t = live.tree();
    let n = t.node(t.handle(id).unwrap()).unwrap();
    let kind = n.kind().as_str().split('@').next().unwrap().to_owned();
    (kind, n.place().unwrap())
}

/// Another such thing is put down as that one lay, `lay` mm from there.
fn bring(
    w: &Seeded,
    (socket, author): (&Path, (Id, Actor)),
    (kind, pose): (String, replica::tree::Place),
    lay: (i64, i64),
) {
    let (_, rules) = served_copy(w);
    let at = pose.position;
    let at = (at.x + lay.0 * 1000, at.z + lay.1 * 1000);
    let mut part = on_ground(w, &rules, &kind, at);
    let Op::Place { at: spot, .. } = &mut part else {
        unreachable!()
    };
    spot.orientation = pose.orientation;
    edit_more(w, socket, author, &[part]);
}

/// The plan `file` staged with its parts, its entries changed first by `change`, the opener in `preset`'s body when
/// one is given. `before`: what the opener does before anybody joins, with the loose parts by the label of the place each was
/// staged for.
fn building(
    tag: &str,
    (file, slots): (&str, &[(String, json::Value)]),
    change: impl FnOnce(&Path),
    preset: Option<&str>,
    before: impl FnOnce(&Seeded, &BTreeMap<String, Id>, &mut Hand, &dyn Fn(&[Op])),
) -> Building {
    use std::fs;
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let plan = json::parse(&fs::read_to_string(kinds.join(file)).unwrap()).unwrap();
    let entries = d.join("entries");
    fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for entry in fs::read_dir(kinds.join(group)).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "json") {
                fs::copy(entry.path(), entries.join(entry.file_name())).unwrap();
            }
        }
    }
    change(&entries);
    fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        if tag == "station-next-near" { 6 } else { 5 },
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    if let Some(preset) = preset {
        install_presets(&w, ["usual", "usual", "usual", "usual", preset]);
    }
    let author = creator(0xe8);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ground = |kind, dx, dz| on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    let mut labels = Vec::new();
    for (label, dx, dz, yaw) in staging(slots, &root, slots.len() == 13) {
        let kind = slot_kind(&slots[number(slots, &label) as usize - 1].1);
        let mut op = ground(kind, dx, dz);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        labels.push((label, *name));
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let stock = labels.into_iter().map(|(l, n)| (l, ids[&n])).collect();
    let site = ids[&1];
    let mut opener = Hand::new(&socket, &w, w.souls[4]);
    opener.walk_to(
        w.ground,
        Vec3::new((x - 10_000) * 1000, 0, (z - 7_500) * 1000),
    );
    assert_eq!(socket_end(&mut opener.s).kind, 1);
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = opener.act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    before(&w, &stock, &mut opener, &|ops| {
        edit_more(&w, &socket, author, ops);
    });
    let mut crew = [0, 1, 2, 3].map(|n| Hand::new(&socket, &w, w.souls[n]));
    for hand in &mut crew {
        hand.send("activity:join", parent, BTreeMap::new());
    }
    for hand in &mut crew {
        assert_eq!(socket_end(&mut hand.s).kind, 1);
    }
    Building {
        w,
        _server: server,
        site,
        parent,
        socket,
        author,
        opener,
        _crew: crew,
    }
}

/// The stool in the world, if there is one.
fn stool_in(w: &Seeded) -> Option<Id> {
    let nodes = served_copy(w).0.tree().to_state().nodes;
    let mut stools = nodes
        .into_iter()
        .filter(|(_, n)| n.kind.as_str().starts_with("eden:stool@"));
    stools.next().map(|(id, _)| id)
}

/// #9185: a Soul who is no member of the build stands at one end of loose part `label`, where a carrier of it must
/// stand. The build says so and names that Soul, asks nobody to join again, and goes on with what needs another place.
/// `goes`: the Soul walks off 15 s after it was first named, and the build finishes. Else it never does: every place but
/// `short` of them is filled, the build still names it, and the place is tried again about once a minute. With a `tag`
/// that ends in `-stool` it sits there on a stool, which is taken away once it has gone.
pub(super) fn station_kept(
    tag: &str,
    (file, hash): (&str, &str),
    label: &str,
    goes: bool,
    short: usize,
) {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = pinned(&kinds.join(file), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let stool = tag.ends_with("-stool");
    let near = tag.ends_with("-near");
    let again = tag == "station-again-near";
    let mut other = Vec3::ZERO;
    let with_stool = |entries: &Path| {
        let to = entries.join("stool.json");
        std::fs::copy(kinds.join("seating/stool.json"), to).unwrap();
    };
    let mut b = building(
        tag,
        (file, slots),
        with_stool,
        None,
        |w, stock, opener, edit| {
            let live = served_copy(w).0;
            let tree = live.tree();
            let n = tree.node(tree.handle(stock[label]).unwrap()).unwrap();
            let load = Load::of(
                &seeded_entries(w)
                    .into_iter()
                    .find(|(k, _)| k == n.kind().as_str().split('@').next().unwrap())
                    .unwrap()
                    .1,
            )
            .unwrap();
            let pose = n.place().unwrap();
            let middle = pose.position;
            let axis = load.lies_along(pose.orientation).unwrap().unwrap();
            let [dx, dz] = Load::stand_at([0, 0], axis, [load.places()[1], 0]);
            let at = Vec3::new(middle.x + dx, 0, middle.z + dz);
            if stool {
                // Clear of the part's end, its front away from it, near enough to shut the working place.
                let [dx, dz] = Load::stand_at([0, 0], axis, [load.places()[1] + 210_000, 0]);
                let (_, rules) = served_copy(w);
                let mut op = on_ground(w, &rules, "eden:stool", (middle.x + dx, middle.z + dz));
                let Op::Place { at, .. } = &mut op else {
                    unreachable!()
                };
                let yaw = (axis[0] as f64).atan2(axis[1] as f64).to_degrees() * 1000.0;
                at.orientation = Quat::from_yaw_mdeg(yaw.round() as i64).unwrap();
                edit(&[op]);
                let got = opener.act("eden:sit", stool_in(w).unwrap(), BTreeMap::new());
                assert_eq!(got.kind, 1, "{tag}: it sits down: {got:?}");
                return;
            }
            let at = if near {
                // Beside the end, leave the opposite fine ring open.
                let (_, rules) = served_copy(w);
                let [dx, dz] = Load::stand_at([0, 0], axis, [0, 410_000]);
                edit(&[on_ground(w, &rules, "eden:stool", (at.x + dx, at.z + dz))]);
                let [dx, dz] = Load::stand_at([0, 0], axis, [0, -765_000]);
                other = Vec3::new(at.x + dx, 0, at.z + dz);
                let [dx, dz] = Load::stand_at([0, 0], axis, [0, -180_000]);
                Vec3::new(at.x + dx, 0, at.z + dz)
            } else {
                at
            };
            opener.walk_to(w.ground, at);
            assert_eq!(socket_end(&mut opener.s).kind, 1, "{tag}: to the station");
            let stands = body_at(w, body_of(w, opener.soul));
            assert!(flat(stands, at) < 100_000, "{tag}: {stands:?} for {at:?}");
        },
    );
    let (w, parent) = (&b.w, b.parent);
    let by = body_of(w, b.opener.soul);
    let stands = body_at(w, by);
    let named = match stool {
        true => format!("{} stands where", replica::world_model::show(by)),
        false => format!("{} is in the way", replica::world_model::show(by)),
    };
    let filled = || {
        let live = served_copy(w).0;
        (1..=slots.len() as u64)
            .filter(|k| in_slot(live.tree(), b.site, *k).is_some())
            .count()
    };
    let says = || {
        said_on(w, parent)
            .filter(|s| s.name == "member.place-unreachable" && s.words.contains(&named))
    };
    let until = |what: &str, secs: u64, done: &mut dyn FnMut() -> bool| {
        let from = world_tick(w);
        // The resumed server runs in real time. Its old test clock has no
        // ticks left, so keep a wall deadline for that phase as well.
        let began = std::time::Instant::now();
        let real_time = again && clock_of(&w.dir).is_none();
        while !done() {
            if again {
                let cap = if real_time { secs } else { 600 };
                assert!(
                    began.elapsed() < Duration::from_secs(cap),
                    "{tag}: {what} timed out, {} filled, {:?}",
                    filled(),
                    said_on(w, parent)
                );
            }
            assert!(
                world_since(w, from) < Duration::from_secs(secs),
                "{tag}: {what}: {} filled, {:?}",
                filled(),
                said_on(w, parent)
            );
            pass(w, Duration::from_millis(500));
        }
        eprintln!(
            "{tag}: {what} after {:?}, {} filled",
            if real_time {
                began.elapsed()
            } else {
                world_since(w, from)
            },
            filled()
        );
    };
    // First named in the log, whatever else the build finds to do in the same moment.
    until("the Soul in the way is named", 240, &mut || {
        waits_since(w, 0, parent)
            .iter()
            .any(|(_, s)| s.words.contains(&named))
    });
    // #6499: the crews take turns, so one may try this part first and be named here with another still to bring. What
    // follows is about the build with nothing else left to do.
    if near {
        until("only its place is left", 90, &mut || {
            filled() == slots.len() - 1 && says().is_some()
        });
    }
    for (at, s) in waits_since(w, 0, parent) {
        eprintln!("{tag}: {at} {s:?}");
        assert!(!s.words.contains("rejoin"), "{tag}: {s:?}");
        if s.words.contains(&named) && !stool {
            assert_eq!((s.tested, s.body), (Some(1), Some(by)), "{tag}: {s:?}");
        }
    }
    if goes {
        pass(w, Duration::from_secs(15));
        assert_eq!(body_at(w, by), stands, "{tag}: nobody moved it");
        if tag == "station-leave-near" {
            let before = filled();
            assert_eq!(before, slots.len() - 1);
            assert_eq!(tree_members(w, parent), Some(4));
            for h in &mut b._crew {
                h.send("activity:leave", parent, BTreeMap::new());
            }
            for h in &mut b._crew {
                let got = socket_end(&mut h.s);
                assert_eq!(got.kind, 1, "{tag}: {got:?}");
            }
            assert_eq!(tree_members(w, parent).unwrap_or(0), 0);
            assert!(said_on(w, parent).is_none());
            let since = logged_all(w).len();
            b.opener.walk_to(
                w.ground,
                Vec3::new(
                    (testworld::SITE_X - 10_000) * 1000,
                    0,
                    (testworld::YARD_Z - 7_500) * 1000,
                ),
            );
            assert_eq!(socket_end(&mut b.opener.s).kind, 1);
            pass(w, Duration::from_secs(61));
            assert!(waits_since(w, since, parent).is_empty());
            assert_eq!(filled(), before);
            return;
        }
        if stool {
            b.opener.send_to("eden:rise", None, BTreeMap::new());
            let got = socket_end(&mut b.opener.s);
            assert_eq!(got.kind, 1, "{tag}: it gets up: {got:?}");
        }
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let off = Vec3::new((x - 10_000) * 1000, 0, (z - 7_500) * 1000);
        let before_second = logged_all(w).len();
        let second = if tag == "station-next-near" {
            let mut hand = Hand::new(&b.socket, w, w.souls[5]);
            hand.walk_to(w.ground, other);
            assert_eq!(socket_end(&mut hand.s).kind, 1);
            let at = body_at(w, body_of(w, hand.soul));
            assert!(flat(at, other) < 60_000, "expected {other:?}, got {at:?}");
            Some(hand)
        } else {
            None
        };
        if again {
            let since = logged_all(w).len();
            let opener_seq = b.opener.sequence;
            let tick = world_tick(w);
            drop((b._server, b.opener, b._crew));
            CLOCKS.lock().unwrap().remove(&w.dir);
            CLOCKED.lock().unwrap().remove(&b.socket);
            let socket = w.dir.with_file_name("r");
            b._server = super::deck_kinds::member_part::restart_on_time(w, tick);
            b._server.line("listening ", 120);
            pass(w, Duration::from_millis(100));
            assert!(clock_of(&w.dir).is_none());
            assert_eq!(tree_members(w, parent), Some(4));
            b.opener = Hand::new(&socket, w, w.souls[4]);
            b.opener.sequence = opener_seq;
            until("same occupant after restart", 45, &mut || {
                waits_since(w, since, parent)
                    .iter()
                    .any(|(_, s)| s.tested == Some(1) && s.body == Some(by))
            });
            assert_eq!(body_at(w, by), stands);
            assert_eq!(filled(), slots.len() - 1);
        }
        b.opener.walk_to(w.ground, off);
        assert_eq!(socket_end(&mut b.opener.s).kind, 1);
        if let Some(mut hand) = second {
            let second = body_of(w, hand.soul);
            assert_ne!(by, second);
            let since = logged_all(w).len();
            until("second occupant", 45, &mut || {
                said_on(w, parent).is_some_and(|s| s.tested == Some(1) && s.body == Some(second))
            });
            assert!(
                waits_since(w, before_second, parent)
                    .iter()
                    .any(|(_, s)| s.tested == Some(1) && s.body == Some(second))
            );
            assert!(
                !waits_since(w, since, parent)
                    .iter()
                    .any(|(_, s)| s.body == Some(by))
            );
            assert_eq!(filled(), slots.len() - 1);
            hand.walk_to(w.ground, Vec3::new(off.x, 0, off.z + 2_000_000));
            assert_eq!(socket_end(&mut hand.s).kind, 1);
        }
        let still = stool_in(w);
        if near {
            assert!(still.is_some());
        } else if let Some(node) = still {
            until("the shut place is said", 120, &mut || {
                said_on(w, parent).is_some_and(|s| {
                    s.name == "member.place-unreachable"
                        && s.words.contains("no ground leads there")
                })
            });
            assert_eq!(filled(), slots.len() - 1, "{tag}: only its place waits");
            let node = Ref::Node(node);
            edit_more(w, &b.socket, b.author, &[Op::Remove { node }]);
        }
        until(
            "the build is finished",
            if near { 45 } else { 300 },
            &mut || filled() == slots.len(),
        );
        if near {
            assert_eq!(stool_in(w), still);
        }
        return;
    }
    // #11082: one who says nothing is led off after its minute, and the build is finished. This one says that it stays.
    until("it is asked aside", 60, &mut || {
        let log = logged_all(w);
        let mut events =
            (log.iter().flat_map(|p| p.effects.iter())).flat_map(|e| e.events.iter().flatten());
        events.any(|v| {
            v.name.as_str() == "souls:make-way"
                && v.fields.contains_key(&8)
                && v.fields.get(&3) == Some(&by.to_value())
        })
    });
    says_it_stays(&mut b.opener, parent, tag);
    until("every other place is filled", 300, &mut || {
        filled() == slots.len() - short && says().is_some()
    });
    let steps = || -> Vec<i64> {
        logged_all(w)
            .iter()
            .flat_map(|p| p.effects.iter())
            .filter(|e| {
                let v = e.events.iter().flatten();
                v.filter(|v| v.name.as_str() == "souls:member-step").count() > 0
            })
            .map(|e| e.envelope.at)
            .collect()
    };
    let from = world_tick(w) * TICK_US;
    pass(w, Duration::from_secs(240));
    assert_eq!(
        filled(),
        slots.len() - short,
        "{tag}: {:?}",
        said_on(w, parent)
    );
    assert!(says().is_some(), "{tag}: {:?}", said_on(w, parent));
    assert_eq!(body_at(w, by), stands, "{tag}: nobody moved it");
    let steps: Vec<i64> = steps().into_iter().filter(|at| *at >= from).collect();
    // Tried again by the clock in rounds, a minute on and then two minutes on: the walks of one round follow each other
    // within seconds. #11082: while that one stays each wait is longer than the last.
    let between: Vec<i64> = (steps.windows(2).map(|p| p[1] - p[0]))
        .filter(|gap| *gap > 30_000_000)
        .collect();
    eprintln!("{tag}: {} steps, {between:?} between rounds", steps.len());
    assert!(
        matches!(between[..], [gap] if gap >= 100_000_000),
        "{tag}: {steps:?}"
    );
}

/// #8717: the plan `file` built from nothing by four, while a Soul 2 m tall who is no member stands at `at` (mm from the
/// plan). It is beside where a part goes at the first of `places`, clear of it by its own radius and not by what the
/// ground leaves round a thing: once the part is in, that Soul would have too little headroom, which is found only as
/// the map with the part in its place is made, after the put was let begin. So each put there is turned back, whichever
/// of the two parts is tried. The place is passed over about a minute after its first refusal and the part is set down;
/// the build goes on to the second; and a minute after it was passed over the first is tried again.
pub(super) fn turned_back(
    tag: &str,
    (file, hash): (&str, &str),
    places: [&str; 2],
    at: (i64, i64),
) {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = pinned(&kinds.join(file), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let [first, second] = places.map(|label| number(slots, label));
    // Their parts are brought only once that Soul stands there.
    let mut brought = Vec::new();
    let mut b = building(
        tag,
        (file, slots),
        |_| (),
        Some("tall"),
        |w, stock, _, edit| {
            let live = served_copy(w).0;
            for label in places {
                brought.push(lying(&live, stock[label]));
                let node = Ref::Node(stock[label]);
                edit(&[Op::Remove { node }]);
            }
        },
    );
    let missed =
        |b: &Building| said_on(&b.w, b.parent).is_some_and(|s| s.name == "member.part-missing");
    let from = world_tick(&b.w);
    while !missed(&b) {
        let now = said_on(&b.w, b.parent);
        assert!(
            world_since(&b.w, from) < Duration::from_secs(90),
            "{tag}: {now:?}"
        );
        pass(&b.w, Duration::from_secs(1));
    }
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let point = Vec3::new((x + at.0) * 1000, 0, (z + at.1) * 1000);
    let stands = stand_at(&b.w, &mut b.opener, tag, point);
    for part in brought {
        bring(&b.w, (&b.socket, b.author), part, (0, 0));
    }
    let (w, site, parent) = (&b.w, b.site, b.parent);

    let worked_on = || worked_on(w, site);
    let until = |what: &str, secs: u64, done: &mut dyn FnMut() -> bool| {
        let from = world_tick(w);
        while !done() {
            assert!(
                world_since(w, from) < Duration::from_secs(secs),
                "{tag}: {what}: {:?}",
                said_on(w, parent)
            );
            pass(w, Duration::from_secs(1));
        }
        eprintln!("{tag}: {what} after {:?}", world_since(w, from));
    };
    until("the first place is worked on", 150, &mut || {
        worked_on().contains(&first)
    });
    let begun = logged_all(w).len();
    let over =
        format!("place {first} is passed over until a minute has passed or a member joins: ");
    until("the first place is passed over", 120, &mut || {
        said_on(w, parent).is_some_and(|s| s.words.starts_with(&over))
    });
    let passed_tick = world_tick(w);
    let waits = waits_since(w, begun, parent);
    let (passed_at, passed) = waits.last().unwrap();
    let why = passed.words.strip_prefix(&over).unwrap();
    let (refused_at, wait) = waits
        .iter()
        .find(|(_, s)| s.words == why)
        .unwrap_or_else(|| panic!("{tag}: said while it was tried: {waits:?}"));
    assert_eq!((&wait.name, wait.tested), (&passed.name, passed.tested));
    let after = passed_at - refused_at;
    eprintln!("{tag}: passed over {after} us after the first refusal");
    assert!((60_000_000..80_000_000).contains(&after), "{tag}: {after}");
    // It was let begin and turned back all that time: the wait was emptied each time a put began.
    let begins = waits.iter().filter(|(_, s)| s.name.is_empty()).count();
    assert!(begins >= 3, "{tag}: {waits:?}");
    let down = logged_all(w)[begun..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:carry-track")
        .any(|v| matches!(&v.fields[&3], Value::Text(t) if t.as_str() == "souls:set-down"));
    assert!(down, "{tag}: the part is set down");
    until("the second place is worked on", 60, &mut || {
        worked_on().contains(&second)
    });
    until("the first place is worked on again", 120, &mut || {
        worked_on().contains(&first)
    });
    let away = world_since(w, passed_tick);
    assert!(away >= Duration::from_secs(59), "{tag}: {away:?}");
    assert_eq!(
        body_at(w, body_of(w, b.opener.soul)),
        stands,
        "{tag}: nobody moved it"
    );
}

/// #10138: a Soul who is no member stands at `at` (mm from the plan), two bodies' width beside where a carrier of the
/// last part `label` must stand (it is brought, `lay` mm from where it was staged, once that Soul stands there), so that
/// carrier is stopped a millimetre or two short of its place. It pressed on for good, and the build said nothing. Now
/// its order ends and the put is asked with all its checks. Where they pass, the build is finished beside that Soul.
/// Else (`named`) the build names it and the crew gives the part up, and the build is finished once it has gone. Nobody
/// is moved.
fn beside_a_carriers_place(
    tag: &str,
    (file, hash): (&str, &str),
    label: &str,
    lay: (i64, i64),
    at: (i64, i64),
    named: bool,
) {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = pinned(&kinds.join(file), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let point = |(dx, dz): (i64, i64)| {
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        Vec3::new((x + dx) * 1000, 0, (z + dz) * 1000)
    };
    // The last part is brought only once the stranger stands there.
    let mut brought = None;
    let mut b = building(
        tag,
        (file, slots),
        |_| (),
        None,
        |w, stock, opener, edit| {
            brought = Some(lying(&served_copy(w).0, stock[label]));
            let node = Ref::Node(stock[label]);
            edit(&[Op::Remove { node }]);
            opener.walk_to(w.ground, point((at.0, at.1 + 8_000)));
            assert_eq!(socket_end(&mut opener.s).kind, 1);
        },
    );
    let (w, parent, site) = (&b.w, b.parent, b.site);
    let filled = || {
        let live = served_copy(w).0;
        let all = 1..=slots.len() as u64;
        all.filter(|k| in_slot(live.tree(), site, *k).is_some())
            .count()
    };
    let until = |what: &str, secs: u64, done: &mut dyn FnMut() -> bool| {
        let from = world_tick(w);
        while !done() {
            if world_since(w, from) >= Duration::from_secs(secs) {
                let now = (filled(), worked_on(w, site), said_on(w, parent));
                let feet = [0, 1, 2, 3, 4].map(|n| body_at(w, body_of(w, w.souls[n])));
                panic!("{tag}: {what}: not in {secs} s: {now:?} {feet:?}");
            }
            pass(w, Duration::from_secs(1));
        }
        let on = world_since(w, from);
        eprintln!(
            "{tag}: {what} after {on:?}, {} filled, {:?}",
            filled(),
            said_on(w, parent)
        );
    };
    until("only the last part is missing", 300, &mut || {
        filled() == slots.len() - 1
    });
    let by = body_of(w, b.opener.soul);
    let stands = stand_at(w, &mut b.opener, tag, point(at));
    bring(w, (&b.socket, b.author), brought.unwrap(), lay);
    if named {
        until("it is named", 40, &mut || {
            said_on(w, parent).is_some_and(|s| s.words.contains(&replica::world_model::show(by)))
        });
        // A put refused for a body in its way is counted for a minute (#8717).
        until("the part is given up", 75, &mut || {
            worked_on(w, site).is_empty()
        });
        assert_eq!(body_at(w, by), stands, "{tag}: nobody moved it");
        b.opener.walk_to(w.ground, point((-10_000, -7_500)));
        assert_eq!(socket_end(&mut b.opener.s).kind, 1);
        until("the build is finished", 90, &mut || filled() == slots.len());
        return;
    }
    until("the build is finished", 60, &mut || filled() == slots.len());
    assert_eq!(body_at(w, by), stands, "{tag}: nobody moved it");
}

#[test]
fn i10138_a_bay_is_finished_beside_a_stranger_who_stops_a_carrier_a_millimetre_short() {
    let at = (1_082, 1_167);
    beside_a_carriers_place("beside-bay", DECK, "sheet_1_2", (0, 0), at, false);
}

#[test]
fn i10138_a_shade_names_a_stranger_who_stops_a_carrier_a_millimetre_short() {
    let at = (-1_423, 2_075);
    beside_a_carriers_place("beside-shade", SHADE, "cloth", (0, 5_000), at, true);
}

/// The places of `site` a crew works on now.
fn worked_on(w: &Seeded, site: Id) -> Vec<u64> {
    let live = served_copy(w).0;
    let goals = live.tree().to_state().nodes.into_values().filter_map(|n| {
        match n.fields.get(&sim::activity::carry::F_GOAL)? {
            Value::Array(v) => match v.as_slice() {
                [at, Value::Uint(slot)] if read_id(at).ok()? == site => Some(*slot),
                _ => None,
            },
            _ => None,
        }
    });
    goals.collect()
}

/// The wait `build`'s node says now, as a member's `look` reads it.
fn said_on(w: &Seeded, build: Id) -> Option<Wait> {
    let live = served_copy(w).0;
    let tree = live.tree();
    let node = tree.node(tree.handle(build)?)?;
    match node.fields().get(&F_MEMBER_WAIT) {
        Some(Value::Map(f)) if !f.is_empty() => Some(wait_of(f)),
        _ => None,
    }
}

/// What the world has said of `build`'s wait in the log's parts from `from` on, each with its world time.
fn waits_since(w: &Seeded, from: usize, build: Id) -> Vec<(i64, Wait)> {
    let parts = logged_all(w);
    parts[from..]
        .iter()
        .flat_map(|p| waits_in(p, build))
        .collect()
}

/// The names of the reasons [`waits_since`] finds, in order.
pub(super) fn reasons_since(w: &Seeded, from: usize, node: Id) -> Vec<String> {
    let said = waits_since(w, from, node).into_iter();
    said.map(|(_, s)| s.name).collect()
}

/// What part `p` of the log says of `build`'s wait, each with its world time.
fn waits_in(p: &replica::effects::Part, build: Id) -> impl Iterator<Item = (i64, Wait)> + '_ {
    p.effects
        .iter()
        .filter(move |e| e.envelope.node == build)
        .flat_map(|e| {
            let words = e.events.iter().flatten();
            words
                .filter(|v| v.name.as_str() == "souls:member-waiting")
                .map(|v| (e.envelope.at, wait_of(&v.fields)))
        })
}

/// A copy of a world served again on the machine's clock, moved on one logged part at a time. That world runs on
/// between two looks at it, so what held when a thing happened is read here, where the copy stands still.
struct Follow {
    copy: replica::apply::Replica,
    read: usize,
}

impl Follow {
    /// From where the stopped world `w` ended.
    fn stopped(w: &Seeded) -> Follow {
        Follow {
            copy: served_copy(w).0,
            read: logged(w).len(),
        }
    }

    /// Takes in what the world has logged since, up to the first part `done` accepts. Whether there was one.
    fn step(
        &mut self,
        w: &Seeded,
        mut done: impl FnMut(&replica::tree::Tree, &replica::effects::Part) -> bool,
    ) -> bool {
        for part in &logged(w)[self.read..] {
            self.copy.apply(part).unwrap();
            self.read += 1;
            if done(self.copy.tree(), part) {
                return true;
            }
        }
        false
    }

    /// [`Follow::step`] until `done` accepts a part. A world that never logs one fails the test.
    fn until(
        &mut self,
        w: &Seeded,
        what: &str,
        mut done: impl FnMut(&replica::tree::Tree, &replica::effects::Part) -> bool,
    ) {
        let start = Instant::now();
        while !self.step(w, &mut done) {
            assert!(start.elapsed() < Duration::from_secs(60), "never {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Soul `n` (0-based) wears a body 700 mm tall, from the ordinary body catalogue: it walks under a part held at the
/// hands, where a set-down would still bury it.
fn short_soul(w: &Seeded, n: usize) {
    let bodies = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"short","hash":"{}","size":"standard","height":700,"hover":0}}]}}"#,
        "31".repeat(32)
    );
    std::fs::write(w.dir.join("bodies.json"), bodies).unwrap();
    let file = w.dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    let (_, json::Value::Arr(rows)) = top.iter_mut().find(|(k, _)| k == "souls").unwrap() else {
        panic!("souls")
    };
    let json::Value::Arr(row) = &mut rows[n] else {
        panic!("a soul's row")
    };
    assert_eq!(row.len(), 3);
    row.push(json::Value::s("short"));
    std::fs::write(file, meta.to_json()).unwrap();
}

/// A thing the size of the pallet of crates that no crew can carry: it has no grip, no take and no carrying crew.
const BLOCK: &str = r#"{"format": "souls-entry/1", "kind": "yard:block", "owner": "thing",
  "geometry": {"bounds_mm": [1000, 1100, 1200]},
  "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// A post 2.4 m tall that no crew can carry.
const POST: &str = r#"{"format": "souls-entry/1", "kind": "yard:post", "owner": "thing",
  "geometry": {"bounds_mm": [200, 2400, 200]},
  "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// A stone too high to step over: a long part put down on it off its middle would tip.
const STONE: &str = r#"{"format": "souls-entry/1", "kind": "yard:stone", "owner": "thing",
  "geometry": {"bounds_mm": [300, 240, 300]},
  "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// The sides of a pen.
const FENCES: [(&str, &str); 2] = [
    (
        "yard_fence.json",
        r#"{"format": "souls-entry/1", "kind": "yard:fence", "owner": "thing",
  "geometry": {"bounds_mm": [200, 2400, 16000]},
  "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#,
    ),
    (
        "yard_fence_across.json",
        r#"{"format": "souls-entry/1", "kind": "yard:fence_across", "owner": "thing",
  "geometry": {"bounds_mm": [10000, 2400, 200]},
  "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#,
    ),
];

/// A low wall, as long as the places beside a body are searched along one line.
const WALL: &str = r#"{"format": "souls-entry/1", "kind": "yard:wall", "owner": "thing",
  "geometry": {"bounds_mm": [6600, 1100, 200]},
  "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// A later edit by the creator who staged the world (`place` used the first sequences).
pub(super) fn edit_more(w: &Seeded, socket: &Path, author: (Id, Actor), ops: &[Op]) {
    let mut maker = connect_socket(socket);
    maker
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    // Each call its own numbers: one used before is answered as it was then, and nothing is edited.
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let first = 100 * CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut basis = 0;
    for seq in first..=first + 20 {
        let bytes = edit_batch_intent(w, author.1, seq, basis, ops.to_vec());
        maker
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        maker.write_all(&bytes).unwrap();
        clock_sent(&maker, clock_of(&w.dir).as_ref(), author.0, seq);
        let got = socket_end(&mut maker);
        if got.reason == "edit.stale" {
            basis = got.version;
            continue;
        }
        assert_eq!(got.kind, 1, "a later edit {got:?}");
        return;
    }
    panic!("stale creator edits")
}

/// A replay of the log stands where the world does (K18): the zone's state hash worked out from the replayed tree,
/// the wait's field in it, and the bodies as the log's ticks last had them, is the one the world wrote with its last
/// tick.
pub(super) fn replayed_state(w: &Seeded, live: &replica::apply::Replica) {
    replayed_after_retire(w, live, None)
}

fn replayed_after_retire(w: &Seeded, live: &replica::apply::Replica, retired: Option<Id>) {
    let rows = logged_all(w);
    let mut poses = BTreeMap::new();
    let mut said = None;
    for part in &rows {
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                poses.insert(id, p);
            }
        }
        if let Some(Value::Bytes(state)) = part.rest.get(&answers::STATE) {
            said = Some(state.clone());
        }
    }
    // The last logged pose can predate a retirement. Account for
    // precisely that removal, then check every body against the live
    // roster before comparing the entire tick's state.
    if let Some(id) = retired {
        let removed: Vec<_> = rows
            .iter()
            .flat_map(|p| &p.effects)
            .filter_map(|e| match &e.body {
                Body::Changes(v) => Some(v),
                _ => None,
            })
            .flatten()
            .filter_map(|r| match r.change {
                Change::Remove { node } if poses.contains_key(&node) => Some(node),
                _ => None,
            })
            .collect();
        assert_eq!(removed, [id]);
        let t = live.tree();
        assert!(t.handle(id).is_none());
        assert!(poses.remove(&id).is_some());
        let mut roster: Vec<_> = w
            .souls
            .iter()
            .flat_map(|s| {
                t.links_at(*s)
                    .iter()
                    .filter(|e| t.ty(e).as_str() == "souls:body-of")
                    .map(|e| t.link(e.link).unwrap().1[0])
            })
            .collect();
        roster.sort();
        assert_eq!(poses.keys().copied().collect::<Vec<_>>(), roster);
    }
    let poses: Vec<_> = poses.into_iter().collect();
    let tree = live
        .tree()
        .state_hashes_whole()
        .expect("the replayed tree's hashes");
    let replayed = answers::state_hash(&tree, &poses);
    assert_eq!(
        Some(replayed.to_vec()),
        said,
        "the replay's state is the world's: {} bodies",
        poses.len()
    );
}

/// Two assemblies need one another's member to make room. The sheet crew
/// may ask its own idle member to move, whichever build was proposed first.
#[test]
fn i9363_a_sheet_crew_can_clear_its_own_member_from_the_joists_passage() {
    crossed_decks("sheet-first", true, CrossingCase::Work);
    crossed_decks("joist-first", false, CrossingCase::Work);
}

#[test]
fn i9363_leaving_the_sheet_crew_gives_the_other_build_no_authority() {
    crossed_decks("sheet-leave", false, CrossingCase::Leave);
    crossed_decks("sheet-stop", false, CrossingCase::Stop);
}

#[test]
fn i9363_restart_does_not_reissue_the_step_from_an_old_refusal() {
    crossed_decks("sheet-restart", false, CrossingCase::Restart);
}

#[test]
fn i9363_a_sheet_made_private_cancels_the_clearance() {
    crossed_decks("sheet-private", false, CrossingCase::Private);
    crossed_decks("sheet-private-station", false, CrossingCase::PrivateStation);
}

#[test]
fn i9363_an_occupied_exit_waits_for_room() {
    crossed_decks("sheet-closed", false, CrossingCase::Closed);
}

#[derive(Clone, Copy)]
enum CrossingCase {
    Closed,
    PrivateStation,
    Private,
    Work,
    Leave,
    Stop,
    Restart,
}

fn crossed_decks(tag: &str, reverse: bool, case: CrossingCase) {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let plan = pinned(
        &kinds.join("construction/deck_single.json"),
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    );
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for f in std::fs::read_dir(kinds.join("construction")).unwrap() {
        let f = f.unwrap();
        if f.path().extension().is_some_and(|x| x == "json") {
            std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
        }
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        if matches!(case, CrossingCase::Closed) {
            7
        } else {
            5
        },
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let author = creator(0xe9);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![];
    // Each plan has one job with loose material, a joist at the near
    // deck and the last sheet of a second deck 28 m to the west.
    for (site, dx, dz, last, skip) in [(1, 0, 0, 11, 8), (2, -28_000, -14_000, 12, 13)] {
        let mut op = ground(field(&plan, "kind"), dx, dz);
        let Op::Place { name, .. } = &mut op else {
            unreachable!()
        };
        *name = site;
        ops.push(op);
        for (i, (_, slot)) in slots.iter().take(last).enumerate() {
            let n = i as u64 + 1;
            if n == skip {
                continue;
            }
            let mut op = ground(slot_kind(slot), 0, 0);
            let Op::Place {
                name, parent, at, ..
            } = &mut op
            else {
                unreachable!()
            };
            *name = site * 100 + n;
            *parent = Ref::New(site);
            at.slot = Some(n);
            at.position = Vec3::ZERO;
            at.support = Support::Slot;
            ops.push(op);
        }
    }
    for (n, dx, dz, yaw) in [(8, 4700, -572, 0), (13, 2773, -623, 24690)] {
        let mut op = ground(slot_kind(&slots[n - 1].1), dx, dz);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = n as u64;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let mut hands: Vec<_> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (hand, (dx, dz)) in hands.iter_mut().zip([
        (5782, -572),
        (3618, -572),
        (3880, -1151),
        (1583, -95),
        (-10000, -4000),
        (1610, 693),
        (904, 273),
    ]) {
        hand.walk_to(w.ground, Vec3::new((x + dx) * 1000, 0, (z + dz) * 1000));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "start {got:?}");
    }
    let bodies: Vec<_> = hands.iter().map(|h| body_of(&w, h.soul)).collect();
    let pin = pinned_activity(&w, "mars:carry_activity");
    let mut builds = [ids[&1], ids[&2]];
    let order = if reverse { [1, 0] } else { [0, 1] };
    for k in order {
        let got = hands[4].act(
            "activity:propose",
            builds[k],
            BTreeMap::from([(1, pin.clone())]),
        );
        assert_eq!(got.kind, 1);
        builds[k] = created_by(&w, &got.entries, "mars:carry_activity@");
    }
    for k in order {
        for hand in &mut hands[k * 2..k * 2 + 2] {
            hand.send("activity:join", builds[k], BTreeMap::new());
            assert_eq!(socket_end(&mut hand.s).kind, 1);
        }
    }

    // First the trailing joist worker, then the leader, stands on the
    // sheet. The five-second crossing expires without a lift.
    pass(&w, Duration::from_millis(5500));
    let worker = bodies[3];
    let stood = body_at(&w, worker);
    let occupied = said_on(&w, builds[1]).unwrap();
    assert_eq!(
        (occupied.name.as_str(), occupied.body),
        ("part.stood-on", Some(bodies[0])),
        "{tag} {occupied:?}"
    );
    assert!(occupied.words.starts_with("place 13 "), "{occupied:?}");
    assert_eq!(where_is(&w, ids[&13]).0, Some(w.ground));
    let before = logged_all(&w).len();
    let worker_join = || {
        let live = served_copy(&w).0;
        let node = live
            .tree()
            .node(live.tree().handle(builds[1]).unwrap())
            .unwrap();
        replica::activity::Node::from_fields(node.fields())
            .unwrap()
            .members
            .iter()
            .find(|m| m.body == worker)
            .unwrap()
            .intent
    };
    let join = worker_join();
    let steps_for = |from, cause| {
        let mut out = vec![];
        for part in logged_all(&w).into_iter().skip(from) {
            for effect in part.effects {
                for event in effect.events.iter().flatten().filter(|e| {
                    e.name.as_str() == "souls:member-step"
                        && e.fields[&2] == worker.to_value()
                        && e.fields.contains_key(&5)
                }) {
                    // Later carry walks belong to the new child. Check
                    // every walk by the waiting build under its fresh join.
                    if cause != join && event.fields[&1] != builds[1].to_value() {
                        continue;
                    }
                    assert_eq!(event.fields[&1], builds[1].to_value());
                    assert_eq!(
                        effect.envelope.cause,
                        replica::effects::Cause::Intent(cause)
                    );
                    out.push((effect.envelope.at, event.fields[&5].clone()));
                }
            }
        }
        out
    };
    let steps = |from| steps_for(from, join);
    if matches!(case, CrossingCase::Closed) {
        // The second carrier and the two bystanders leave the blocking
        // worker no clear step. Both crews must keep naming the right body.
        pass(&w, Duration::from_secs(4));
        assert!(steps(before).is_empty());
        assert_eq!(body_at(&w, worker), stood);
        let held = said_on(&w, builds[0]).unwrap();
        assert_eq!(
            (held.name.as_str(), held.body),
            ("part.way-blocked", Some(worker))
        );
        assert_eq!(said_on(&w, builds[1]).unwrap(), occupied);
        for (i, dz) in [(5, 5_000), (6, 4_000)] {
            hands[i].walk_to(w.ground, Vec3::new((x + 1583) * 1000, 0, (z + dz) * 1000));
            assert_eq!(socket_end(&mut hands[i].s).kind, 1);
        }
        pass(&w, Duration::from_secs(15));
        assert_eq!(in_slot(served_copy(&w).0.tree(), ids[&1], 8), Some(ids[&8]));
        return;
    }
    if !matches!(case, CrossingCase::Leave) {
        pass(&w, Duration::from_secs(1));
        let sent = steps(before);
        assert_eq!(sent.len(), 1, "{tag} {sent:?}");
        assert!(flat(body_at(&w, worker), stood) >= 500_000);
        if matches!(case, CrossingCase::Private | CrossingCase::PrivateStation) {
            let station = matches!(case, CrossingCase::PrivateStation);
            if station {
                for _ in 0..40 {
                    if said_on(&w, builds[1])
                        .is_some_and(|v| v.words.contains("passing the pickup place"))
                    {
                        break;
                    }
                    pass(&w, Duration::from_millis(100));
                }
                let reason = said_on(&w, builds[1]).unwrap();
                assert!(reason.words.contains("passing the pickup place"));
                assert_eq!(reason.body, Some(bodies[0]));
                assert_eq!(steps(before), sent);
            }
            edit_more(
                &w,
                &socket,
                author,
                &[Op::Set {
                    node: Ref::Node(ids[&13]),
                    field: replica::who_may::F_ACCESS,
                    to: Value::Uint(2),
                }],
            );
            assert!(
                replica::who_may::private_to(served_copy(&w).0.tree(), ids[&13], hands[3].soul)
                    .is_some()
            );
            let parts = logged_all(&w);
            let changed = parts
                .iter()
                .rposition(|part| {
                    part.effects.iter().any(|e| {
                        let Body::Changes(changes) = &e.body else {
                            return false;
                        };
                        changes.iter().any(|ch| {
                            let Change::Set {
                                node, field, to, ..
                            } = &ch.change
                            else {
                                return false;
                            };
                            *node == ids[&13]
                                && *field == replica::who_may::F_ACCESS
                                && to == &Value::Uint(2)
                        })
                    })
                })
                .expect("the access edit");
            let stopped = if station {
                let here = body_at(&w, worker);
                pass(&w, Duration::from_micros(TICK_US as u64));
                let reason = said_on(&w, builds[1]).unwrap();
                assert_eq!(reason.name, "object.private", "{reason:?}");
                assert_eq!(reason.body, None);
                here
            } else {
                let (here, commit) = last_row_in(&parts[changed..=changed], worker).unwrap();
                assert!(sent[0].0 / TICK_US < commit as i64);
                // Bodies step before the next build pass cancels the grant.
                // The existing order advances at most one tick and is not renewed.
                pass(&w, Duration::from_micros(TICK_US as u64));
                let (stopped, step) = last_row_in(&logged_all(&w), worker).unwrap();
                eprintln!(
                    "clearance order tick {} access {commit} step {step} distance {} um",
                    sent[0].0 / TICK_US,
                    flat(here, stopped)
                );
                assert_eq!(step, commit + 1);
                assert!(flat(here, stopped) <= 70_000);
                stopped
            };
            pass(&w, Duration::from_secs(2));
            assert_eq!(steps(before), sent);
            assert_eq!(body_at(&w, worker), stopped);
            let sheet = replica::world_model::show(ids[&13]);
            assert!(
                waits_since(&w, changed, builds[1])
                    .iter()
                    .all(|(_, v)| v.thing != Some(ids[&13])
                        && !v.words.contains(&sheet)
                        && !v.words.contains("passing the pickup place"))
            );
            return;
        }
        if matches!(case, CrossingCase::Restart) {
            let tick = world_tick(&w);
            drop((hands, server));
            CLOCKS.lock().unwrap().remove(&w.dir);
            CLOCKED.lock().unwrap().remove(&socket);
            let since = logged_all(&w).len();
            let mut world = Follow::stopped(&w);
            let resumed = super::deck_kinds::member_part::restart_on_time(&w, tick);
            resumed.line("listening ", 120);
            world.until(&w, "made a fresh decision", |_, p| {
                waits_in(p, builds[1]).any(|(_, v)| v != occupied)
            });
            pass(&w, Duration::from_secs(2));
            let later = steps(since);
            assert!(
                !later.iter().any(|(_, p)| *p == sent[0].1),
                "old step reissued: {later:?}"
            );
            return;
        }
    }
    if matches!(case, CrossingCase::Leave | CrossingCase::Stop) {
        let got = hands[3].act("activity:leave", builds[1], BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
        if matches!(case, CrossingCase::Stop) {
            let since = logged_all(&w).len();
            let here = body_at(&w, worker);
            pass(&w, Duration::from_secs(2));
            assert!(steps(since).is_empty());
            assert_eq!(body_at(&w, worker), here);
            let got = hands[3].act("activity:join", builds[1], BTreeMap::new());
            assert_eq!(got.kind, 1, "{got:?}");
            let replacement = worker_join();
            assert_ne!(replacement, join);
            // The sheet goes 34 m, and is seated there. How long it takes hangs on where along the way its crew
            // turns; the way with it is no detour, at most a quarter longer, and its end is the place.
            let (joined, mut at, mut walked) = (world_tick(&w), body_at(&w, worker), 0);
            while in_slot(served_copy(&w).0.tree(), ids[&2], 13).is_none() {
                assert!(world_tick(&w) - joined < 120 * 20, "never seated");
                let lies = where_is(&w, ids[&13]).0 == Some(w.ground);
                pass(&w, Duration::from_secs(1));
                let now = body_at(&w, worker);
                let step = flat(std::mem::replace(&mut at, now), now);
                walked += if lies { 0 } else { step };
            }
            let took = (world_tick(&w) - joined) / 20;
            eprintln!(
                "{tag}: seated {took} s after the join, the worker walked {walked} um with it"
            );
            assert!(walked < 42_500_000, "{walked}");
            assert!(!steps_for(since, replacement).is_empty());
            assert_eq!(
                in_slot(served_copy(&w).0.tree(), ids[&2], 13),
                Some(ids[&13])
            );
            return;
        }
    }
    pass(&w, Duration::from_secs(10));
    let passage = waits_since(&w, 0, builds[0]);
    assert!(
        passage
            .iter()
            .any(|(_, wait)| wait.name == "part.way-blocked" && wait.body == Some(worker)),
        "{tag} {passage:?}"
    );
    if matches!(case, CrossingCase::Leave) {
        assert!(steps(before).is_empty());
        assert_eq!(body_at(&w, worker), stood);
        let still = said_on(&w, builds[0]).unwrap();
        assert_eq!(still.body, Some(worker), "{still:?}");
        assert_eq!(in_slot(served_copy(&w).0.tree(), ids[&1], 8), None);
        return;
    }
    // After clearing the passage, the worker can already be back at the
    // pickup. One outward walk and at most one return under the same join.
    let pickup = waits_since(&w, before, builds[1]);
    assert!(
        pickup
            .iter()
            .any(|(_, wait)| wait.name == "part.way-blocked"
                && wait.body == Some(bodies[0])
                && wait.words.contains("passing the pickup place")),
        "{tag} {pickup:?}"
    );
    let issued = steps(before);
    assert!(issued.len() <= 2, "{tag} {issued:?}");
    assert_eq!(
        in_slot(served_copy(&w).0.tree(), ids[&1], 8),
        Some(ids[&8]),
        "{tag} {passage:?}"
    );
    // Check the trip as well as both seats. At 56.5 seconds the sheet
    // may still be held but the worker has crossed the yard to its deck.
    pass(&w, Duration::from_secs(40));
    let destination = Vec3::new((x - 28_000) * 1000, 0, (z - 14_000) * 1000);
    let near = flat(body_at(&w, worker), destination);
    assert!(
        near <= 4_000_000,
        "{tag}: worker {near} µm from the second site"
    );
    pass(&w, Duration::from_secs(10));
    let (live, _) = served_copy(&w);
    assert_eq!(
        in_slot(live.tree(), ids[&2], 13),
        Some(ids[&13]),
        "{tag} {:?}",
        said_on(&w, builds[1])
    );
    for a in builds {
        let node = live.tree().node(live.tree().handle(a).unwrap()).unwrap();
        assert_eq!(
            replica::activity::Node::from_fields(node.fields())
                .unwrap()
                .members
                .len(),
            2
        );
    }
    replayed_state(&w, &live);
}

/// #9341. One joist, a pallet at its positive end and no other work.
/// The negative end is free from pickup or opens after the crew reaches the pallet.
fn opposite_end(tag: &str, late: bool) {
    let d = scratch(tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let plan = pinned(
        &kinds.join("construction/deck_single.json"),
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    );
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let target = number(slots, "joist_1_1");
    let open = slot_kind(&slots[target as usize - 1].1);
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for f in std::fs::read_dir(kinds.join("construction")).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            std::fs::copy(&path, entries.join(path.file_name().unwrap())).unwrap();
        }
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X - 28000, testworld::YARD_Z - 14000);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        3,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let author = creator(0xe9);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (i, (label, slot)) in slots.iter().enumerate() {
        if label == "joist_1_1" || (i >= 6 && slot_kind(slot) != open) {
            continue;
        }
        let mut op = ground(slot_kind(slot), 0, 0);
        let Op::Place {
            name, parent, at, ..
        } = &mut op
        else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        *parent = Ref::New(1);
        at.slot = Some(i as u64 + 1);
        at.position = Vec3::ZERO;
        at.support = Support::Slot;
        ops.push(op);
    }
    let stock = ops.len() as u64 + 1;
    let sign = if late { -1 } else { 1 };
    for (kind, dx, dz) in [
        (open, sign * 4700, 1178),
        ("mars:pallet_crates", 2267, -1924),
        ("mars:pallet_crates", -2267, -1924),
    ]
    .into_iter()
    .take(if late { 3 } else { 2 })
    {
        let mut op = ground(kind, dx, dz);
        let Op::Place { name, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let (site, part, pallet) = (ids[&1], ids[&stock], ids[&(stock + 1)]);
    let here = place_in(served_copy(&w).0.tree(), w.ground, pallet);
    assert_eq!((here.2.x, here.2.z), ((x + 2267) * 1000, (z - 1924) * 1000));
    let mut hands: Vec<_> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (h, (dx, dz)) in
        hands
            .iter_mut()
            .zip([(-10000, -4000), (sign * 6200, 1178), (sign * 3200, 1178)])
    {
        h.walk_to(w.ground, Vec3::new((x + dx) * 1000, 0, (z + dz) * 1000));
    }
    for h in &mut hands {
        assert_eq!(socket_end(&mut h.s).kind, 1);
    }
    let got = hands[0].act(
        "activity:propose",
        site,
        BTreeMap::from([(1, pinned_activity(&w, "mars:carry_activity"))]),
    );
    assert_eq!(got.kind, 1);
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    for h in &mut hands[1..] {
        assert_eq!(h.act("activity:join", build, BTreeMap::new()).kind, 1);
    }
    if late {
        let from = world_tick(&w);
        loop {
            pass(&w, Duration::from_millis(250));
            if let Some(wait) = said_on(&w, build)
                && wait.name == "part.out-of-reach"
            {
                assert!(wait.loose && wait.thing == Some(pallet), "{wait:?}");
                break;
            }
            assert!(world_since(&w, from) < Duration::from_secs(60));
        }
        let id = ids[&(stock + 2)];
        super::member_bay::edit_from(
            &w,
            &socket,
            author,
            100,
            &[Op::Remove {
                node: Ref::Node(id),
            }],
            false,
        );
        assert!(served_copy(&w).0.tree().handle(id).is_none());
    }
    seated_in(&w, build, part, (site, target), tag);
    assert_eq!(place_in(served_copy(&w).0.tree(), w.ground, pallet), here);
}

#[test]
fn i9341_joist_open_at_pickup() {
    opposite_end("joist-open", false);
}

#[test]
fn i9341_joist_open_after_arrival() {
    opposite_end("joist-open-late", true);
}

/// #9202. The frames need real holders. After each lift the creator places a post in the route.
/// The first post is removed after set-down. A second crew then takes the same part to the same
/// place and meets a different post. Neither attempt reaches a fit.
#[test]
fn i9202_a_beam_set_down_on_the_way_twice_says_why() {
    twice_on_way("beam-twice", false, PostAccess::Public);
}
#[test]
fn i9202_a_rail_set_down_on_the_way_twice_says_why() {
    twice_on_way("rail-twice", true, PostAccess::Public);
}

#[test]
fn i9202_a_private_post_is_not_identified_on_the_build() {
    twice_on_way("rail-private", true, PostAccess::Private);
}

#[test]
fn i9202_a_newly_private_post_disappears_from_current_and_later_waits() {
    twice_on_way("beam-now-private", false, PostAccess::Changed);
}

#[test]
fn i9202_the_count_and_its_wait_do_not_survive_a_restart() {
    twice_on_way("rail-cold", true, PostAccess::Restart);
}

enum PostAccess {
    Restart,
    Public,
    Private,
    Changed,
}

fn twice_on_way(tag: &str, shade: bool, access: PostAccess) {
    let mut private = matches!(access, PostAccess::Private);
    let mut again = false;
    use super::member_bay::edit_from;
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (file, hash, goal) = if shade {
        (
            "carpentry/shade_site.json",
            "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
            "rail_l",
        )
    } else {
        (
            "construction/deck_single.json",
            "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
            "beam_1_high_l",
        )
    };
    let plan = pinned(&kinds.join(file), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let target = number(slots, goal);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let mut loose = None;
    let b = building(
        tag,
        (file, slots),
        |entries| {
            std::fs::write(entries.join("yard_post.json"), POST).unwrap();
            for (name, entry) in FENCES {
                std::fs::write(entries.join(name), entry).unwrap();
            }
        },
        None,
        |w, stock, _, edit| {
            let part = stock[goal];
            loose = Some(part);
            let mut ops: Vec<_> = stock
                .iter()
                .filter(|(s, id)| **id != part && number(slots, s) > 2)
                .map(|(_, id)| Op::Remove {
                    node: Ref::Node(*id),
                })
                .collect();
            ops.push(Op::Move {
                node: Ref::Node(part),
                at: Spot {
                    slot: None,
                    position: Vec3::new((x - 8000) * 1000, 0, z * 1000),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: w.ground,
                        height: 0,
                    },
                },
            });
            edit(&ops);
        },
    );
    let (w, site, build, socket, author, part) =
        (&b.w, b.site, b.parent, &b.socket, b.author, loose.unwrap());
    let (_, rules) = served_copy(w);
    let ground = |kind: &str, dx: i64| on_ground(w, &rules, kind, ((x + dx) * 1000, z * 1000));
    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let initial = sim::log::recover(&base).unwrap();
    assert!(initial.torn.is_none());
    let mut cursor = sim::log::At {
        record: initial.first + initial.records.len() as u64,
        offset: initial.end as u64,
        crc: initial.last_crc,
    };
    let mut goals = BTreeMap::new();
    let mut reasons = BTreeMap::new();
    let mut post = None;
    let mut downs: BTreeMap<u64, Vec<(Id, i64)>> = BTreeMap::new();
    let mut work = Vec::new();
    let mut at_second = None;
    // How long it is watched after the second set-down: less than the minute after which the place is tried again. A
    // way for the beam to three other places is looked for meanwhile, each in full.
    let watched = if shade { 10_000_000 } else { 40_000_000 };
    let start = world_tick(w);
    while world_tick(w) - start < 2400 {
        let stop_at_second = matches!(access, PostAccess::Changed | PostAccess::Restart)
            && work.len() == 2
            && at_second.is_none();
        pass(
            w,
            Duration::from_millis(if stop_at_second { 50 } else { 250 }),
        );
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&base, &tail, cursor)
            .unwrap()
            .unwrap();
        assert!(chunk.torn.is_none());
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        let rows: Vec<_> = chunk
            .records
            .iter()
            .filter(|r| !sim::recorder::is_input(r))
            .map(|r| replica::effects::Part::read(r).unwrap())
            .collect();
        for e in rows.iter().flat_map(|p| p.effects.iter()) {
            for event in e.events.iter().flatten() {
                let f = &event.fields;
                match event.name.as_str() {
                    "souls:carry-track" | "souls:carry-set-down"
                        if read_id(&f[&2]).unwrap() == part =>
                    {
                        let Value::Text(phase) = &f[&3] else {
                            unreachable!()
                        };
                        if phase.as_str() == "souls:lifted" {
                            let places = worked_on(w, site);
                            let [slot] = places.as_slice() else {
                                panic!("unexpected places {places:?}")
                            };
                            work.push(*slot);
                            goals.insert(read_id(&f[&1]).unwrap(), *slot);
                            if work.len() > 2 {
                                assert_ne!(*slot, target, "a passed-over place was tried again");
                                continue;
                            }
                            assert_eq!(*slot, target);
                            let lifts = work.len() as u64;
                            let dx = if lifts == 1 { -5900 } else { -3900 };
                            // The new post is ahead of the beam and outside the carriers' paths.
                            let mut ops = vec![ground("yard:post", dx)];
                            let hidden = private && lifts == 2;
                            if hidden {
                                ops.push(Op::Set {
                                    node: Ref::New(1),
                                    field: replica::who_may::F_ACCESS,
                                    to: Value::Uint(2),
                                });
                            }
                            let p =
                                edit_from(w, socket, author, 20_000 + 100 * lifts, &ops, true)[&1];
                            assert_eq!(
                                replica::who_may::private_to(
                                    served_copy(w).0.tree(),
                                    p,
                                    w.souls[0]
                                )
                                .is_some(),
                                hidden
                            );
                            let at = where_is(w, p).2;
                            assert_eq!((at.x, at.z), ((x + dx) * 1000, z * 1000));
                            post = Some(p);
                        }
                        if event.name.as_str() == "souls:carry-set-down" {
                            let crew = read_id(&f[&1]).unwrap();
                            let slot = goals[&crew];
                            assert_eq!(phase.as_str(), "souls:carry-blocked");
                            assert_eq!(post, Some(read_id(&f[&6]).unwrap()));
                            let failures = downs.entry(slot).or_default();
                            failures.push((crew, e.envelope.at));
                            assert!(failures.len() <= 2);
                            if slot == target && failures.len() == 2 {
                                assert_ne!(failures[0].0, failures[1].0);
                                at_second = Some(e.envelope.at);
                                if !shade {
                                    // The beam itself has room to be led round the post to another place. A pen round
                                    // its crew leaves it no way to any, as many as are tried. A body has a way out: a
                                    // passage 850 mm wide with a corner, round which no 2.7 m beam goes.
                                    let pen = [
                                        ("yard:fence", -3150, 0),
                                        ("yard:fence", -14_200, 0),
                                        ("yard:fence_across", -8250, -6100),
                                        ("yard:fence_across", -9100, -6300),
                                        ("yard:fence_across", -8250, 6100),
                                        ("yard:fence_across", -9100, 7150),
                                    ];
                                    let sides: Vec<Op> = (1..)
                                        .zip(pen)
                                        .map(|(n, (kind, dx, dz))| {
                                            let at = ((x + dx) * 1000, (z + dz) * 1000);
                                            let mut op = on_ground(w, &rules, kind, at);
                                            let Op::Place { name, .. } = &mut op else {
                                                unreachable!()
                                            };
                                            *name = n;
                                            op
                                        })
                                        .collect();
                                    edit_from(w, socket, author, 20_205, &sides, true);
                                }
                            }
                            if slot == target && failures.len() == 1 {
                                edit_from(
                                    w,
                                    socket,
                                    author,
                                    20_150,
                                    &[Op::Remove {
                                        node: Ref::Node(post.take().unwrap()),
                                    }],
                                    true,
                                );
                            }
                        }
                        if at_second.is_none() {
                            assert_ne!(phase.as_str(), "souls:fit");
                        }
                    }
                    "souls:member-waiting" if e.envelope.node == build => {
                        let r = wait_of(f);
                        if r.name == "souls:carry-blocked" {
                            let slot = *downs
                                .keys()
                                .find(|&&n| {
                                    r.words.starts_with(&format!("place {n} is passed over"))
                                })
                                .expect("a place the crew tried");
                            assert_eq!(f.get(&8), Some(&Value::Uint(slot)));
                            let Body::Changes(changes) = &e.body else {
                                panic!("a wait's effect")
                            };
                            if let Some(kept) = event.changes.iter().find_map(|k| {
                                match &changes[*k as usize].change {
                                    Change::Set {
                                        node,
                                        field: F_MEMBER_WAIT,
                                        to: Value::Map(to),
                                        ..
                                    } if *node == build => Some(to),
                                    _ => None,
                                }
                            }) {
                                assert_eq!(kept.keys().copied().collect::<Vec<_>>(), [2, 3, 8]);
                                assert_eq!(kept[&8], Value::Uint(slot));
                                assert_eq!(kept[&2], f[&2]);
                                assert!(
                                    !wait_of(kept)
                                        .words
                                        .contains(&replica::world_model::show(post.unwrap()))
                                );
                            }
                            let failures = &downs[&slot];
                            assert_eq!(failures.len(), 2);
                            let second = failures[1].1;
                            // Said at once, and again after each other place that is tried.
                            let within = if reasons.contains_key(&slot) {
                                watched
                            } else {
                                10_000_000
                            };
                            assert!((second..=second + within).contains(&e.envelope.at));
                            assert_eq!(r.body, None);
                            assert_eq!(r.thing, post.filter(|_| !private));
                            assert_eq!(r.tested, (!private).then_some(0));
                            assert_eq!(
                                r.words.contains(&replica::world_model::show(post.unwrap())),
                                !private
                            );
                            let changed = matches!(access, PostAccess::Changed);
                            if let Some(before) = reasons.insert(slot, work.len()) {
                                let other = work[before..].iter().any(|&n| n != slot);
                                assert!(other, "a repeat without other work");
                                again |= other && slot == target;
                            }
                            if matches!(access, PostAccess::Restart) {
                                let id = post.unwrap();
                                let tick = world_tick(w);
                                drop((b._server, b.opener, b._crew));
                                let wait =
                                    said_on(w, build).expect("replay keeps the public cause");
                                assert_eq!(wait.name, r.name);
                                assert_eq!((wait.thing, wait.tested), (None, None));
                                assert!(!wait.words.contains(&replica::world_model::show(id)));
                                CLOCKS.lock().unwrap().remove(&w.dir);
                                CLOCKED.lock().unwrap().remove(socket);
                                let mut world = Follow::stopped(w);
                                let server =
                                    super::deck_kinds::member_part::restart_on_time(w, tick);
                                server.line("listening ", 120);
                                let mut first = None;
                                world.until(w, "withdrew the old wait", |_, p| {
                                    first = waits_in(p, build).next();
                                    first.is_some()
                                });
                                let (now, first) = first.unwrap();
                                assert!(first.name != r.name, "{first:?}");
                                assert!(now / TICK_US <= tick + 2);
                                assert_eq!(tree_members(w, build), Some(4));
                                return;
                            }
                            if changed && !private {
                                assert_eq!(slot, target);
                                let id = post.unwrap();
                                let pose = where_is(w, id);
                                let before = said_on(w, build).expect("late reader sees the cause");
                                assert_eq!(before.name, r.name);
                                assert!(
                                    before
                                        .words
                                        .starts_with(&format!("place {target} is passed over"))
                                );
                                assert!(before.words.contains("blocked"));
                                assert!(before.words.contains("minute"));
                                assert_eq!((before.thing, before.tested), (None, None));
                                assert!(!before.words.contains(&replica::world_model::show(id)));
                                edit_from(
                                    w,
                                    socket,
                                    author,
                                    20_225,
                                    &[Op::Set {
                                        node: Ref::Node(id),
                                        field: replica::who_may::F_ACCESS,
                                        to: Value::Uint(2),
                                    }],
                                    true,
                                );
                                assert_eq!(where_is(w, id), pose);
                                assert!(
                                    replica::who_may::private_to(
                                        served_copy(w).0.tree(),
                                        id,
                                        w.souls[0]
                                    )
                                    .is_some()
                                );
                                if let Some(wait) = said_on(w, build) {
                                    assert_eq!(
                                        wait.thing, None,
                                        "newly private post left on current wait"
                                    );
                                    assert!(!wait.words.contains(&replica::world_model::show(id)));
                                }
                                private = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if at_second.is_some_and(|at| world_tick(w) * TICK_US > at + watched) {
            break;
        }
    }
    eprintln!("{tag} second set-down {at_second:?}, work {work:?}, waits {reasons:?}");
    assert!(at_second.is_some());
    if matches!(access, PostAccess::Changed) {
        assert!(
            again,
            "the original place was reconsidered after another delivery"
        );
    }
    assert!(reasons.contains_key(&target));
    assert!(work.iter().any(|&n| n != target));
    for (slot, failures) in downs {
        assert_eq!(reasons.contains_key(&slot), failures.len() == 2);
    }
    if !private {
        let before = logged_all(w).len();
        edit_from(
            w,
            socket,
            author,
            20_250,
            &[Op::Remove {
                node: Ref::Node(post.unwrap()),
            }],
            false,
        );
        pass(w, Duration::from_secs(10));
        assert!(
            logged_all(w)[before..]
                .iter()
                .flat_map(|p| p.effects.iter())
                .flat_map(|e| e.events.iter().flatten())
                .any(|v| v.name.as_str() == "souls:carry-track"
                    && read_id(&v.fields[&2]).unwrap() == part
                    && matches!(&v.fields[&3], Value::Text(s) if s.as_str() == "souls:lift")),
            "the build retries once the post is gone"
        );
    }
}
