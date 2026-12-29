//! #6503: the joined build in the ways a live sitting varies it, every night. `member_bay.rs` a1 proves one build: four
//! Souls beside the stock, joining together, nobody else near. Here the same plan is built with who joins when, from
//! where, the stock and the bystanders each changed in turn. The plan is an argument: the shade runs the same code.
//!
//! Every run writes one row, passed or not ([`Row`]): places filled, joints made, leaves answered, the longest time the
//! build stood still with no reason published on its node, and the ticks in which a body's middle was over stock lying
//! loose (what #8555 waits on: a count, not a bar).
//!
//! A variant that fails is marked `gap: #n` with its open issue: the nightly table says NOT PROVED for it (ci.sh
//! `gap_rows`). Whoever fixes the issue runs it by name with `--ignored` and marks it `nightly` again once it passes.
use super::member_bay::{field, number, pinned, place, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;
use replica::effects::Part;
use replica::rules::json::Value as J;
use replica::tree::Place;
use replica::world_model::{plain, show};
use sim::activity::F_MEMBER_WAIT;
use sim::activity::carry::F_LOAD;
use std::collections::BTreeSet;
use worldd::assembly::in_slot;
use worldd::engine::steps::F_MEMBER_ACTIVITY;

const DECK: (&str, &str, usize) = (
    "construction/deck_single",
    "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    24,
);
/// How near its site or its opener a build is joined from, µm (#9184).
const JOIN_WITHIN: i64 = 8_000_000;

const SHADE: (&str, &str, usize) = (
    "carpentry/shade_site",
    "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
    6,
);
/// The longest a build may stand still without a published reason, ticks (10 s).
const QUIET_MOST: i64 = 10_000_000 / TICK_US;
/// A build that fills no place for this long has stopped, ticks (4 minutes). A bound on the test, not a rule of the build.
const STOPPED: i64 = 240_000_000 / TICK_US;
/// A run takes no more real time than this: the leg has a limit of its own, and says nothing more once past it.
const REAL_MOST: Duration = Duration::from_secs(12 * 60);
/// A leave is answered within this much world time once every place is filled, ticks (1 minute).
const LEAVE_MOST: i64 = 60_000_000 / TICK_US;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stock {
    /// Where the plan's fixture lists it.
    Listed,
    /// Every piece this many mm off its listed point, each the next way round; the first goes this many quarter turns
    /// on from +x.
    Off(i64, usize),
    /// Laid out from the plan by `tools/playtest/rack-bay/layout-stock.mjs`.
    FromPlan,
    /// Where the fixture lists it, but for this place's piece, this many mm from the plan.
    But(&'static str, i64, i64),
}

struct Variant {
    plan: (&'static str, &'static str, usize),
    /// The order in which the four send `join`.
    order: [usize; 4],
    stock: Stock,
    /// The fourth join comes this long after the third.
    fourth_after: Duration,
    /// #6499: the third to join leaves at once, before anything is lifted, and joins again 40 s later. Three cannot
    /// brace what they would raise, so meanwhile nothing is touched, the build says how many more it takes, and the
    /// first to join, who would hold the first part, gets away too.
    short: bool,
    /// The four start 15 m from the plan, the stock between them and it.
    far: bool,
    /// One carrier leaves with a part in its hands, and a fifth Soul joins.
    change: bool,
    /// A Soul that never joins stands at this point (mm from the plan) from the start, beside a part's way, and moves
    /// off once the world has said for this many seconds why it waits (#9201).
    stranger: Option<(i64, i64, i64)>,
    /// A Soul that never joins waits at the first point (mm from the plan). Once a crew has lifted this part, it walks
    /// to the second, into that crew's way, stays there for a minute and goes (#9242).
    walks_in: Option<(&'static str, [(i64, i64); 2])>,
    /// The part must not be left where the crew stands with it: they keep it in hand and the build says why (#9242).
    kept_in_hand: bool,
    /// The one who proposes and a Soul that never joins walk to the plan before the four join, and stay (#9242).
    onlookers: bool,
    /// The same two walk to these points (mm from the plan), inside it, before the four join, stay there for two minutes,
    /// say so when they are asked aside (#11082), and go (#9242).
    within: Option<[(i64, i64); 2]>,
    /// One of those two is in the build's way: it must be asked aside, and named in what the build waits for.
    in_the_way: bool,
    /// A Soul that never joins stands where a carrier must. It moves off once the world has said for 15 s why it waits.
    bystander: bool,
    /// The plan, its stock and everybody's places are turned this far round the plan's point, thousandths of a degree.
    turned: i64,
    /// #9356: once the crew holds a part it cannot put down where it is to be raised, and before the build has it put
    /// down elsewhere, its carriers ask to leave and are watched until they have left ([`no_rest`]); the build is not
    /// followed further.
    no_rest: bool,
    /// #9356: with `no_rest`, a Soul that never joins first walks to where the held part lay and stays there. With
    /// `clears`, it walks there as soon as the part is lifted.
    back_taken: bool,
    /// #6503: a part that has no rest where it is to be raised is put down again ([`put_down`]) and the build names what
    /// lies there ([`named`]); each time that is taken aside, and the build goes on.
    clears: bool,
    /// #6503: with `clears`, the build is not followed past its first place.
    first: bool,
    /// #6503: with `clears`, what is named is taken aside while the crew carries the part away, not once it is down.
    on_way: bool,
    /// #9356: with `change`, the carrier asks to leave once its crew has walked its lifted part a metre on, with
    /// four places filled, not at the lift.
    walking: bool,
    /// #9428: with `no_rest`, what the crew's way back meets ([`Meets`]).
    meets: Option<Meets>,
    /// #9242: a crew finds no place to carry its part aside to: the world looks for none.
    no_aside: bool,
}

/// What a way back meets, and the creator who lays it there over this socket.
type Met<'a> = (Meets, (Id, Actor), &'a Path);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meets {
    /// A Soul that never joined stands where the part would come down, and goes after 20 s.
    Soul,
    /// A Soul that never joined stands beside the held part, between its carriers, and says that it stays (#11082).
    Beside,
    /// A wall stands where the part would come down.
    Wall,
    /// A part of the same kind lies exactly where the held one lay.
    Same,
    /// A beam lies across where the held one lay, off its middle.
    Across,
}

const PLAIN: Variant = Variant {
    plan: DECK,
    order: [0, 1, 2, 3],
    stock: Stock::Listed,
    fourth_after: Duration::ZERO,
    short: false,
    far: false,
    change: false,
    stranger: None,
    walks_in: None,
    kept_in_hand: false,
    onlookers: false,
    within: None,
    in_the_way: false,
    bystander: false,
    turned: 0,
    no_rest: false,
    clears: false,
    first: false,
    on_way: false,
    meets: None,
    back_taken: false,
    walking: false,
    no_aside: false,
};

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_1_the_joins_come_in_another_order() {
    let order = [3, 1, 0, 2];
    run("join order", "v1", Variant { order, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_2_the_fourth_joins_a_minute_after_the_third() {
    let fourth_after = Duration::from_secs(60);
    run(
        "fourth a minute late",
        "v2",
        Variant {
            fourth_after,
            ..PLAIN
        },
    );
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_3_the_four_join_from_15_m_beyond_the_stock() {
    run("join from 15 m", "v3", Variant { far: true, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_4_the_stock_is_laid_out_from_the_plan() {
    let stock = Stock::FromPlan;
    run("stock from the plan", "v4", Variant { stock, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_5_every_piece_lies_off_its_listed_point() {
    let stock = Stock::Off(300, 0);
    run("stock 0.3 m off", "v5", Variant { stock, ..PLAIN });
}

/// Every piece 0.2 m off its listed point, in each of the four ways round: which piece lies nearer whose way differs
/// with each. Before #9244 three of the four did not finish: two stopped at 3 of 13 places, one at 12. In the second
/// and the fourth a beam of the stock lies where a frame's foot is to stand, another where the other's is: the frame is
/// put down again, the beam is named, and once each is taken aside the build is finished ([`Variant::clears`]).
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_first_way_round() {
    off("stock 0.2 m off", "v9a", 0);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_second_way_round() {
    off("stock 0.2 m off, a quarter round", "v9b", 1);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_third_way_round() {
    off("stock 0.2 m off, half round", "v9c", 2);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_fourth_way_round() {
    off("stock 0.2 m off, three quarters round", "v9d", 3);
}

/// #9356: the crew holds a frame it can neither walk on nor put straight down where it stands. The two whose hands it
/// needs ask to leave. Each leave is accepted at once and waits; the crew carries the frame the few steps back to
/// where it lay, which the world checked before the first step, and puts it down there; then both leaves are done.
/// Until it was decided that a crew which cannot safely put its load down may first carry it a few steps to a spot the
/// world has checked, this layout held for the whole request; that holding, where there is no such spot, is the
/// case below.
#[test]
fn i9356_a_carrier_who_cannot_rest_its_part_here_carries_it_back_and_leaves() {
    let (stock, no_rest) = (Stock::Off(200, 1), true);
    let v = Variant {
        stock,
        no_rest,
        ..PLAIN
    };
    run("a leave carried back, a quarter round", "i9356e", v);
}

/// As above, the stock the other way round.
#[test]
fn i9356_a_carrier_who_cannot_rest_its_part_here_carries_it_back_the_other_way_round() {
    let (stock, no_rest) = (Stock::Off(200, 3), true);
    let v = Variant {
        stock,
        no_rest,
        ..PLAIN
    };
    run("a leave carried back, three quarters round", "i9356d", v);
}

/// As the first, the plan, its stock and everybody's places turned 30 degrees: the place back and each holder's
/// place there are worked out off the world's axes. The way back is still straight; none with a turn is known.
#[test]
fn i9356_a_carrier_carries_its_part_back_in_a_build_turned_30_degrees() {
    let v = Variant {
        stock: Stock::Off(200, 1),
        no_rest: true,
        turned: 30_000,
        ..PLAIN
    };
    run("a leave carried back, turned 30 degrees", "i9356t", v);
}

/// #9356: the same crew and frame, and a Soul that never joined stands where the frame lay, so there is no checked
/// place to carry it back to, nor one aside (#9242). The two whose hands it needs ask to leave: each request waits, says so every 10 s, and
/// at its own expiry is refused in words that say the Soul is still in the crew and still holds. A second request
/// waits again and can be cancelled. Hands, feet and part never move.
#[test]
fn i9356_a_carrier_with_no_place_to_rest_its_part_keeps_hold_and_is_told_at_expiry() {
    by_themselves();
    let (stock, no_rest) = (Stock::Off(200, 1), true);
    let v = Variant {
        stock,
        no_rest,
        back_taken: true,
        no_aside: true,
        ..PLAIN
    };
    run("a leave with no rest, a quarter round", "i9356b", v);
}

/// #9356: a carrier asks to leave while its crew walks a part on. The walk ends, the part comes straight down with
/// every hand on it, the leaver goes, and the build ends with five.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn i9356_one_leaves_while_walking_a_part_on_and_a_fifth_joins() {
    let (change, walking) = (true, true);
    let v = Variant {
        change,
        walking,
        ..PLAIN
    };
    run("one leaves on the way, a fifth joins", "i9356w", v);
}

/// #9356: a carrier asks to leave at the lift of a part that lay 0.2 m off its listed point. The part comes straight
/// down again with every hand on it, the leaver goes, and the build ends with five.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn i9356_one_leaves_at_the_lift_of_stock_lying_off_the_first_way_round() {
    let (change, stock) = (true, Stock::Off(200, 0));
    let v = Variant {
        change,
        stock,
        ..PLAIN
    };
    run("stock 0.2 m off, one leaves at the lift", "i9356a", v);
}

/// #9202: a beam that goes on the far side of the deck is carried round to it. As variant 5, each piece the opposite way.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_10_every_piece_lies_off_the_opposite_way() {
    let stock = Stock::Off(300, 2);
    let name = "stock 0.3 m off, half round";
    run(name, "v10", Variant { stock, ..PLAIN });
}

/// #9304: the plan, its stock and everybody's starting places turn together.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_11_the_bay_lies_at_an_odd_angle() {
    run(
        "bay turned by 37 degrees",
        "v-angle-37",
        Variant {
            turned: 37_000,
            ..PLAIN
        },
    );
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_lies_at_an_odd_angle() {
    run(
        "shade turned by 37 degrees",
        "vs-angle-37",
        Variant {
            plan: SHADE,
            turned: 37_000,
            ..PLAIN
        },
    );
}

fn off(name: &'static str, tag: &str, turns: usize) {
    let (stock, clears) = (Stock::Off(200, turns), turns % 2 == 1);
    let v = Variant {
        stock,
        clears,
        ..PLAIN
    };
    run(name, tag, v);
}

/// #6503: the frame a crew has lifted has no rest where it is laid down to be raised: it would tip on two beams on one
/// side of the place, and one of them shuts the other side. Nobody asks to leave. The crew carries it back to where it
/// lay and puts it down, the build names that beam, and once it is taken aside the frame is raised.
#[test]
fn i6503_a_frame_with_no_rest_at_its_place_is_put_down_again_and_what_lies_there_is_named() {
    let (stock, clears, first) = (Stock::Off(200, 1), true, true);
    let v = Variant {
        stock,
        clears,
        first,
        ..PLAIN
    };
    run("a frame with no rest, a quarter round", "i6503r", v);
}

/// #6503: as above, and the beam is taken aside while the crew is just carrying the frame away: the build does not wait
/// for it to be moved once more.
#[test]
fn i6503_what_lies_there_is_taken_aside_while_the_crew_carries_the_frame_away() {
    let (stock, clears, first, on_way) = (Stock::Off(200, 1), true, true, true);
    let v = Variant {
        stock,
        clears,
        first,
        on_way,
        ..PLAIN
    };
    run("a way cleared on the way back", "i6503w", v);
}

/// #6503: as above, and a Soul that never joined stands where the frame lay: it is put down at the nearest clear place.
#[test]
fn i6503_a_frame_with_no_rest_is_put_down_beside_when_somebody_stands_where_it_lay() {
    let (stock, clears, first, back_taken) = (Stock::Off(200, 3), true, true, true);
    let v = Variant {
        stock,
        clears,
        first,
        back_taken,
        ..PLAIN
    };
    run("a frame with no rest, its place taken", "i6503t", v);
}

/// #9201: the one who leaves steps clear of the part it carried, of the build's places and of its loose parts, so the
/// crew that takes the part up again is not held by its body.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_6_one_leaves_while_carrying_and_a_fifth_joins() {
    let change = true;
    run(
        "one leaves, a fifth joins",
        "v6",
        Variant { change, ..PLAIN },
    );
}

/// #9201: a Soul that never joined stands beside the second frame's way, 0.9 m from where its back carrier stands,
/// where the one who left stood in variant 6 before a leaver stepped clear. The crew lifts the frame and its leader
/// cannot walk it on. The build says so within 10 s; after 30 s the world gives the walk up and asks the set-down; the
/// stranger moves off 40 s after the first word, and the build goes on to its end.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_8_a_stranger_stands_beside_a_lifted_parts_way() {
    let stranger = Some((2_900, -2_081, 40));
    run("a stranger by the way", "v8", Variant { stranger, ..PLAIN });
}

#[test]
fn i6499_three_raise_no_frame_they_cannot_brace_and_a_fourth_sets_the_build_going() {
    let short = true;
    run("three of four", "i6499s", Variant { short, ..PLAIN });
}

/// The same on a plan that is no rack.
#[test]
fn i6499_three_put_up_no_bent_they_cannot_brace_and_a_fourth_sets_the_shade_going() {
    let v = Variant {
        plan: SHADE,
        short: true,
        ..PLAIN
    };
    run("the shade, three of four", "i6499ss", v);
}

/// #9242: a Soul that never joined walks to where the front carrier of a crew must go, once the crew has lifted the first
/// frame, and stays there for a minute. The build must say within 10 s who stands by the way, and keep the part in hand
/// where the crew stands with it, on the build's own beams, for nobody would get to its ends again there. By the world's
/// minute or a little later the part is down.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_11_somebody_walks_into_a_crews_way_for_a_minute() {
    let walks_in = Some(("frame_1", [(1_300, 1_444), (0, 1_444)]));
    let v = Variant {
        walks_in,
        kept_in_hand: true,
        ..PLAIN
    };
    run("somebody walks into the way", "v11", v);
}

/// #9242: as variant 11, but that Soul stands 0.5 m farther on, where the frame would not rest: at 30 s it is set down,
/// the crew's hands free, its place passed over and tried again. The second frame must go up and the bay finish.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_somebody_stands_just_beyond_a_crews_place_for_a_minute() {
    let walks_in = Some(("frame_1", [(1_300, 1_950), (0, 1_950)]));
    let v = Variant { walks_in, ..PLAIN };
    run("somebody just beyond the place", "v12", v);
}

/// #9242 on a plan that is no rack: the same as two carry a rail of the shade, which lies 3.6 m from its place. (Not its
/// cloth: that is fed in only from right under its place, with or without anybody in the way, #9172.) The rail is set
/// down for the body too, and from where it then lies it cannot be fed in, as the cloth cannot.
#[test]
#[ignore = "gap: #9172"]
fn variant_shade_somebody_walks_into_a_rails_way_for_a_minute() {
    let v = Variant {
        plan: SHADE,
        walks_in: Some(("rail_l", [(-1_800, 3_500), (-1_800, 963)])),
        stock: Stock::But("rail_l", -5_000, 0),
        ..PLAIN
    };
    run("the shade, somebody in the way", "vs11", v);
}

/// #9242: two who are in no crew are sent to the plan by its name before the work begins, and stay there. They end beside
/// it, so the build goes on to its end as if they were not there.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_two_come_to_see_and_stay() {
    let onlookers = true;
    run("onlookers", "v12b", Variant { onlookers, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_two_come_to_see_and_stay() {
    let v = Variant {
        plan: SHADE,
        onlookers: true,
        ..PLAIN
    };
    run("onlookers, the shade", "vsh3", v);
}

/// #9242: two who are in no crew stand inside the plan, at its middle, before the work begins, and stay for two minutes:
/// they walked to a point, so nobody sent them beside it. One is asked aside, and says that it stays (#11082). Whoever has
/// said so is never moved. The build names one of them, keeps nobody's hands full for them for good, and goes on to its
/// end once they have gone.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_two_stand_inside_the_plan_for_two_minutes() {
    let within = Some([(0, 0), (700, 0)]);
    let v = Variant {
        within,
        in_the_way: true,
        ..PLAIN
    };
    run("two inside", "v12in", v);
}

/// ... and wherever in it they stood: by one end of it, by the other, and at its long side.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_two_stand_by_one_end_of_the_plan_for_two_minutes() {
    let within = Some([(-350, -2_000), (350, -2_000)]);
    run("two at one end", "v12in1", Variant { within, ..PLAIN });
}

/// By the other end there is nothing but the build's own stock to lay the frame on, so high that nobody would get to its
/// ends again: the crew keeps it in hand, says why, and lays it on bare ground farther off.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_two_stand_by_the_other_end_of_the_plan_for_two_minutes() {
    let within = Some([(-350, 2_000), (350, 2_000)]);
    run(
        "two at the other end",
        "v12in2",
        Variant { within, ..PLAIN },
    );
}

/// By the side the frame would lie over the place where the other is to stand: held there, that one's holder could not let
/// go of it until it is braced, nor could this one be lifted from beneath them.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_two_stand_at_the_side_of_the_plan_for_two_minutes() {
    let within = Some([(-900, -700), (-900, 700)]);
    run("two at the side", "v12in3", Variant { within, ..PLAIN });
}

/// ... and with nobody there at all, the first frame lying from the start with one end where the second is to stand.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_12_one_frame_lies_where_the_other_is_to_stand() {
    let stock = Stock::But("frame_1", 0, -3_240);
    run(
        "one frame on the other's place",
        "v12on",
        Variant { stock, ..PLAIN },
    );
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_two_stand_at_its_side_for_two_minutes() {
    let v = Variant {
        plan: SHADE,
        within: Some([(-900, -700), (-900, 700)]),
        ..PLAIN
    };
    run("two at the shade's side", "vsh4", v);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_two_stand_inside_it_for_two_minutes() {
    let v = Variant {
        plan: SHADE,
        within: Some([(0, 0), (700, 0)]),
        ..PLAIN
    };
    run("two inside the shade", "vshin", v);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_7_a_bystander_stands_where_a_carrier_must() {
    let bystander = true;
    run("bystander", "v7", Variant { bystander, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_a_plan_that_is_no_rack() {
    run(
        "the shade",
        "vs",
        Variant {
            plan: SHADE,
            ..PLAIN
        },
    );
}

/// #9201 on a plan that is no rack: one carrier of the shade leaves with a part in its hands and a fifth joins. The one
/// who left steps clear of the part, and the build goes on to its end.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_one_leaves_while_carrying_and_a_fifth_joins() {
    let change = true;
    run(
        "the shade, one leaves, a fifth joins",
        "vs6",
        Variant {
            plan: SHADE,
            change,
            ..PLAIN
        },
    );
}

/// The shade's stock laid out as a site list lays it: its bents lie on the ground and are raised (#9133), where the
/// listed stock stands them up.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_from_stock_laid_out_from_the_plan() {
    shade_from_plan("vl");
}

pub(super) fn shade_from_plan(tag: &str) {
    let v = Variant {
        plan: SHADE,
        stock: Stock::FromPlan,
        ..PLAIN
    };
    run("the shade, stock from the plan", tag, v);
}

/// #9172: the shade's cloth lies behind it, so that its crew brings it in along the line it is fed on: two of them walk on
/// under the frames, between their posts.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_its_cloth_lies_behind_it() {
    let v = Variant {
        plan: SHADE,
        stock: Stock::But("cloth", 0, 6000),
        ..PLAIN
    };
    run("the shade, its cloth behind it", "vb", v);
}

/// How long after somebody came to stand in a crew's way its part is down at the latest, s: the minute after which the world
/// does a step that gets nowhere, and a quarter of one for that step itself, judged, lowered and let go of.
const DOWN_BY: i64 = 75;

/// What came of somebody walking into a crew's way (#9242), in ticks of the world.
#[derive(Debug)]
struct InWay {
    crew: Id,
    at: Vec3,
    /// Since when somebody stands there.
    since: Option<i64>,
    /// When the build's own word first named that body.
    named: Option<i64>,
    /// When the crew was over, its part set down, and how many places were filled then.
    down: Option<(i64, usize)>,
    /// When the build first said that body stands where the part would rest: it is held until then, never set on it.
    under: Option<i64>,
    /// How many places were filled as it walked in; once it has gone, how many more while it stood there.
    filled: usize,
    gone: bool,
}

impl InWay {
    fn faults(of: Option<&InWay>) -> Vec<String> {
        let Some(InWay {
            since: Some(since),
            named,
            down,
            under,
            ..
        }) = of
        else {
            return vec!["nobody came to stand in a crew's way".into()];
        };
        let s = |ticks: i64| ticks * TICK_US / 1_000_000;
        let mut out = Vec::new();
        // The world counts from when the crew came no nearer, which may be a little after somebody stood there.
        match named {
            Some(t) if s(t - since) <= 12 => {}
            said => out.push(format!(
                "who stands in the way was said {:?} s after",
                said.map(|t| s(t - since))
            )),
        }
        match down.map(|d| d.0).or(*under) {
            Some(t) if s(t - since) <= DOWN_BY => {}
            other => out.push(format!(
                "the part was set down {:?} s after somebody stood in the way",
                other.map(|t| s(t - since))
            )),
        }
        out
    }
}

/// One run's result, written when it goes, a panic among the ways it can. In the nightly leg (`NIGHTLY_ROWS` names a
/// file) it goes straight to the job's log, past the test's captured output, so a leg cut off at its time limit has said
/// it, and to that file, for the run's summary.
struct Row {
    name: &'static str,
    plan: String,
    places: (usize, usize),
    joints: (usize, usize),
    leaves: (usize, usize),
    quiet: i64,
    /// What the build was at when it stood still the longest.
    quiet_at: String,
    in_stock: i64,
    from: i64,
    now: i64,
    faults: Vec<String>,
}

impl Drop for Row {
    fn drop(&mut self) {
        let s = |ticks: i64| ticks as f64 * TICK_US as f64 / 1e6;
        if std::thread::panicking() && self.faults.is_empty() {
            self.faults.push("the test panicked".into());
        }
        let line = format!(
            "| {} | {} | {}/{} | {}/{} | {}/{} | {:.1} s | {} | {:.0} s | {} |",
            self.name,
            self.plan,
            self.places.0,
            self.places.1,
            self.joints.0,
            self.joints.1,
            self.leaves.0,
            self.leaves.1,
            s(self.quiet),
            self.in_stock,
            s(self.now - self.from),
            if self.faults.is_empty() {
                "pass".into()
            } else {
                format!("FAIL: {}", self.faults.join("; ").replace(['|', '\n'], " "))
            }
        );
        eprintln!("{line}");
        if let Some(file) = std::env::var_os("NIGHTLY_ROWS") {
            let _ = std::io::stderr().write_all(format!("nightly row: {line}\n").as_bytes());
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .expect("the rows' file");
            // One write a row: the variants run side by side.
            f.write_all(format!("{line}\n").as_bytes()).expect("a row");
        }
    }
}

/// The boxes a kind fills, mm, in its own frame: its solids, else its bounds, standing on its origin.
fn boxes(entry: &J) -> Vec<[[i64; 2]; 3]> {
    let ints = |v: &J| -> Vec<i64> {
        v.arr()
            .unwrap()
            .iter()
            .map(|n| match n {
                J::Int(i) => i64::try_from(*i).unwrap(),
                other => panic!("a whole number: {other:?}"),
            })
            .collect()
    };
    let g = entry.get("geometry").expect("a geometry");
    if let Some(solids) = g.get("solids_mm").and_then(J::arr)
        && !solids.is_empty()
    {
        return solids
            .iter()
            .map(|s| {
                let [x, z, hx, hz, yaw, low, high] = ints(s)[..] else {
                    panic!("a solid of seven numbers")
                };
                assert_eq!(yaw % 90_000, 0, "a solid square to its kind");
                let (hx, hz) = if yaw % 180_000 == 0 {
                    (hx, hz)
                } else {
                    (hz, hx)
                };
                [[x - hx, x + hx], [low, high], [z - hz, z + hz]]
            })
            .collect();
    }
    let [w, h, d] = ints(g.get("bounds_mm").expect("bounds"))[..] else {
        panic!("three bounds")
    };
    vec![[[-w / 2, w / 2], [0, h], [-d / 2, d / 2]]]
}

/// Whether feet at `at` are over (within 0.3 m above the ground) one of `boxes` lying with the pose `p`.
fn over(boxes: &[[[i64; 2]; 3]], p: Place, at: Vec3) -> bool {
    flat(at, p.position) < 4 * M
        && (0..=60).any(|k| {
            let v = v3(at.x, at.y + k * 5_000, at.z)
                .minus(p.position)
                .and_then(|v| p.orientation.unrotate(v))
                .unwrap();
            boxes.iter().any(|b| {
                [v.x, v.y, v.z]
                    .iter()
                    .zip(b)
                    .all(|(v, [low, high])| (low * 1000..=high * 1000).contains(v))
            })
        })
}

/// The plan's stock as `layout-stock.mjs` lays it out round Souls who stand at `people` (mm from the plan):
/// (place, dx, dz, yaw), as [`staging`] says it.
fn from_plan(root: &Path, plan: &Path, people: &[(i64, i64)]) -> Vec<(String, i64, i64, i64)> {
    const LAY: &str = r"
import { readFileSync, readdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [root, plan, people] = process.argv.slice(1);
const { layoutStock } = await import(pathToFileURL(`${root}/tools/playtest/rack-bay/layout-stock.mjs`));
const read = f => JSON.parse(readFileSync(f, 'utf8'));
const kindEntries = new Map(['construction', 'carpentry'].flatMap(d => readdirSync(`${root}/content/kinds/${d}`)
  .filter(f => f.endsWith('.json')).map(f => read(`${root}/content/kinds/${d}/${f}`))).map(e => [e.kind, e]));
const out = layoutStock(read(plan), [0, 0, 0], { kindEntries, startingPeopleMm: JSON.parse(people) });
if (!out.ok) { console.error(JSON.stringify(out)); process.exit(1); }
for (const r of out.rows) console.log([r.place, r.atMm[0], r.atMm[2], r.yawMdeg].join(' '));
";
    let people = format!(
        "[{}]",
        people
            .iter()
            .map(|(x, z)| format!("[{x},{z}]"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let out = Command::new("node")
        .args(["--input-type=module", "-e", LAY])
        .arg(root)
        .arg(plan)
        .arg(people)
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "the layout: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| {
            let mut w = l.split(' ');
            let place = w.next().unwrap().to_owned();
            let mut n = || w.next().unwrap().parse::<f64>().unwrap().round() as i64;
            (place, n(), n(), n())
        })
        .collect()
}

fn run(name: &'static str, tag: &str, v: Variant) {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let kinds = root.join("content/kinds");
    let (file, hash, joints) = v.plan;
    let plan_file = kinds.join(format!("{file}.json"));
    let plan = pinned(&plan_file, hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let n = slots.len();
    let mut row = Row {
        name,
        plan: field(&plan, "kind").to_owned(),
        places: (0, n),
        joints: (0, joints),
        leaves: (0, 4),
        quiet: 0,
        quiet_at: String::new(),
        in_stock: 0,
        from: 0,
        now: 0,
        faults: Vec::new(),
    };
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    // Six Souls are born in a ring a metre round this point: the four beside the stock, then the one who proposes the
    // build and one more, who first walk out of the way.
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let people = [
        (-3000, -5000),
        (-3500, -4134),
        (-4500, -4134),
        (-5000, -5000),
        (-10_000, -7_500),
        (-10_000, -5_500),
    ];
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        6,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let content = J::Obj(seeded_entries(&w));
    let structure = sim::structure::Structure::from_entries(&content);
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let no_aside = [("WORLDD_TEST_NO_ASIDE", "1")];
    let server = serve_clocked_env(&w, &socket, if v.no_aside { &no_aside } else { &[] });
    server.line("listening ", 120);
    let round = Quat::from_yaw_mdeg(v.turned).unwrap();
    let point = |dx: i64, dz: i64| {
        let d = round.rotate(v3(dx * 1000, 0, dz * 1000)).unwrap();
        v3(x * 1000 + d.x, 0, z * 1000 + d.z)
    };

    // The plan and its stock.
    let mut rows = match v.stock {
        Stock::FromPlan => from_plan(&root, &plan_file, &people),
        _ => staging(slots, &root, n == 13),
    };
    if let Stock::Off(by, turns) = v.stock {
        for (k, r) in rows.iter_mut().enumerate() {
            let (dx, dz) = [(by, 0), (0, by), (-by, 0), (0, -by)][(k + turns) % 4];
            (r.1, r.2) = (r.1 + dx, r.2 + dz);
        }
    }
    if let Stock::But(place, dx, dz) = v.stock {
        let row = rows.iter_mut().find(|r| r.0 == place).expect("its place");
        (row.1, row.2) = (dx, dz);
    }
    assert_eq!(rows.iter().map(|r| &r.0).collect::<BTreeSet<_>>().len(), n);
    eprintln!("{name}: stock {rows:?}");
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| {
        let at = point(dx, dz);
        on_ground(&w, &rules, k, (at.x, at.z))
    };
    let facing = |yaw: i64| Quat::from_yaw_mdeg(yaw + v.turned).unwrap();
    let labels: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    let mut whole = ground(field(&plan, "kind"), 0, 0);
    let Op::Place { at, .. } = &mut whole else {
        unreachable!()
    };
    at.orientation = facing(0);
    let mut ops = vec![whole];
    for (label, dx, dz, yaw) in rows {
        let kind = slot_kind(&slots[number(slots, &label) as usize - 1].1);
        let mut op = ground(kind, dx, dz);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = facing(yaw);
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    // Names past these are the pieces a kind comes with.
    let stock: BTreeSet<Id> = (2..=n as u64 + 1).map(|name| ids[&name]).collect();
    assert_eq!(stock.len(), n);

    // Where everybody starts.
    let mut hands = [0, 1, 2, 3, 4, 5].map(|k| Hand::new(&socket, &w, w.souls[k]));
    let go = |hand: &mut Hand, to: Vec3, what: &str| {
        hand.walk_to(w.ground, to);
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        let off = flat(body_at(&w, body_of(&w, hand.soul)), to);
        assert!(off <= sim::orders::ARRIVED, "{what}: {off} µm short");
    };
    // A Soul has its body from its first intent on, so each walks to its place, the four beside the stock too.
    for (k, hand) in hands.iter_mut().enumerate() {
        let to = match k {
            0..4 if v.far => point(15_000, k as i64 * 1_500 - 2_250),
            _ => point(people[k].0, people[k].1),
        };
        go(hand, to, &format!("Soul {k} to its starting place"));
    }
    let bodies = [0, 1, 2, 3, 4, 5].map(|k| body_of(&w, w.souls[k]));
    if let Some((dx, dz, _)) = v.stranger {
        go(&mut hands[5], point(dx, dz), "the stranger");
    }
    if let Some((_, [(dx, dz), _])) = v.walks_in {
        go(&mut hands[5], point(dx, dz), "the one who will walk in");
    }
    if v.bystander {
        // The first place's part, as the world lies it: where its entry stands the carrier at its far end.
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let first = slot_kind(&slots[0].1);
        let node = stock
            .iter()
            .map(|id| t.node(t.handle(*id).unwrap()).unwrap())
            .find(|p| plain(p.kind().as_str()) == first)
            .expect("the first place's stock");
        let crew = replica::kinds::crew::Crew::read(content.get(first).unwrap())
            .unwrap()
            .expect("a crew section");
        assert_eq!(crew.put_off_mm, None, "its carriers stand on its line");
        let [_, [cx, cy, cz]] = crew.carry_mm.expect("its carriers' places");
        let p = node.place().unwrap();
        let at = p
            .orientation
            .rotate(v3(cx * 1000, cy * 1000, cz * 1000))
            .and_then(|c| p.position.plus(c))
            .unwrap();
        go(&mut hands[5], v3(at.x, 0, at.z), "the bystander");
    }
    let see = |hand: &mut Hand| {
        let got = hand.act("eden:walk", site, BTreeMap::new());
        assert_eq!(got.kind, 1, "{name}: a walk to the plan: {got:?}");
        let at = body_at(&w, body_of(&w, hand.soul));
        let off = flat(at, v3(x * 1000, 0, z * 1000));
        eprintln!(
            "{name}: an onlooker ends {} mm from the plan's point",
            off / 1000
        );
        off
    };
    let beside = v.onlookers.then(|| [4, 5].map(|k| see(&mut hands[k]))[1]);
    let mut stayers = v.within.map(|at| {
        for (k, (dx, dz)) in [4, 5].into_iter().zip(at) {
            let to = v3((x + dx) * 1000, 0, (z + dz) * 1000);
            go(&mut hands[k], to, "one who stands inside");
        }
        [4, 5].map(|k| body_at(&w, bodies[k]))
    });

    let came = stayers;

    // The build, read from the log as the world writes it.
    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let initial = sim::log::recover(&base).unwrap();
    let mut cursor = sim::log::At {
        record: initial.first + initial.records.len() as u64,
        offset: initial.end as u64,
        crc: initial.last_crc,
    };
    let (mut copy, _) = served_copy(&w);
    let mut feet = bodies.map(|b| body_at(&w, b));
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[4].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "proposed: {got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    // A join. A Soul that starts more than 8 m from the site and from the build's opener, and is told that it stands
    // too far, does what that says once: it walks over and joins again. That is no fault: the refusal gave the next
    // step and the step worked. A second refusal fails the run, and so does one to a Soul that stands nearer.
    let told = std::cell::Cell::new(0);
    let joined = std::cell::RefCell::new(BTreeMap::new());
    let join = |hand: &mut Hand| loop {
        hand.send("activity:join", parent, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let node = t.node(t.handle(parent).unwrap()).unwrap();
        let crew = replica::activity::Node::from_fields(node.fields()).unwrap();
        let (first, own) = (
            body_at(&w, crew.members[0].body),
            body_at(&w, body_of(&w, hand.soul)),
        );
        let d = flat(first, own);
        let off_site = flat(own, v3(x * 1000, 0, z * 1000));
        if got.kind == 2
            && got.reason == "together.too-far"
            && told.get() < 1
            && d.min(off_site) > JOIN_WITHIN
        {
            told.set(told.get() + 1);
            eprintln!(
                "{name}: the joiner stands {} mm from the site's point and {} mm from the opener",
                off_site / 1000,
                d / 1000
            );
            eprintln!("{name}: told {:?}: walks over and joins again", got.detail);
            // The place the refusal names is one its body can walk to; a point on the line to the opener need not be.
            let [sx, sy, sz] = got.stand.as_ref().expect("a place to stand").at;
            hand.walk_to(w.ground, v3(sx, sy, sz));
            let got = socket_end(&mut hand.s);
            assert_eq!(got.kind, 1, "walked over: {got:?}");
            continue;
        }
        assert_eq!(got.kind, 1, "joined: {got:?}");
        joined.borrow_mut().insert(hand.soul, got.entries.clone());
        break;
    };
    let mut to_join = v.order.to_vec();
    let mut fourth = (!v.fourth_after.is_zero()).then(|| to_join.pop().unwrap());
    // #10180: how many more the build says it needs, on its node, and none in a wait that is for something else.
    let more = || {
        let (now, _) = served_copy(&w);
        let node = now.tree().node(now.tree().handle(parent).unwrap()).unwrap();
        match node.fields().get(&F_MEMBER_WAIT) {
            Some(Value::Map(wait)) => match wait.get(&10) {
                Some(Value::Uint(n)) => Some((*n, wait.get(&4).cloned())),
                _ => None,
            },
            _ => None,
        }
    };
    for (k, left) in to_join.into_iter().zip((0..4).rev()) {
        join(&mut hands[k]);
        if v.short && left > 0 {
            pass(&w, Duration::from_secs(3));
            assert_eq!(more(), Some((left, None)), "{name}: {left} more to join");
        }
    }
    if v.short {
        let mut leave = |k: usize| {
            let got = hands[k].act("activity:leave", parent, BTreeMap::new());
            assert_eq!(got.kind, 1, "{name}: Soul {k} leaves empty-handed: {got:?}");
        };
        leave(v.order[2]);
        pass(&w, Duration::from_secs(40));
        let (now, _) = served_copy(&w);
        let node = |c: &replica::apply::Replica, id: Id| {
            let n = c.tree().node(c.tree().handle(id).unwrap()).unwrap();
            (
                n.parent(),
                n.slot(),
                n.place(),
                n.fields().get(&F_MEMBER_WAIT).cloned(),
            )
        };
        for id in &stock {
            assert_eq!(
                node(&now, *id),
                node(&copy, *id),
                "{name}: touched by three"
            );
        }
        let Some(Value::Map(wait)) = node(&now, parent).3 else {
            panic!("{name}: the build does not say what it waits for")
        };
        let said = |k: u64| match wait.get(&k) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            other => panic!("{name}: {other:?}"),
        };
        eprintln!("{name}: three say {}: {}", said(2), said(3));
        assert_eq!(said(2), "member.crew-missing");
        let words = "is held until it is braced, which takes 4 together; this build has 3; next: 1 more join this build";
        assert!(said(3).ends_with(words), "{}", said(3));
        assert_eq!(wait.get(&10), Some(&Value::Uint(1)));
        leave(v.order[0]);
        for k in [v.order[0], v.order[2]] {
            join(&mut hands[k]);
        }
    }
    let third_at = world_tick(&w);
    row.from = third_at;
    let answered = |hand: &Hand| {
        let key = (encode(&hand.soul.to_value()).unwrap(), hand.sequence);
        let clock = clock_of(&w.dir).expect("a test clock");
        clock.lock().unwrap().answered.contains(&key)
    };
    let solid: BTreeMap<Id, Vec<[[i64; 2]; 3]>> = {
        let t = copy.tree();
        stock
            .iter()
            .map(|id| {
                let node = t.node(t.handle(*id).unwrap()).unwrap();
                let kind = plain(node.kind().as_str());
                (*id, boxes(content.get(kind).unwrap()))
            })
            .collect()
    };

    let mut placed: BTreeMap<u64, Id> = BTreeMap::new();
    let mut last_place = third_at;
    let mut last = String::from("the joins");
    // The last tick at which the build got on, or said why it did not.
    let mut got_on = third_at;
    let mut reason = String::new();
    let mut said_since = None;
    let mut anchors = feet;
    let (mut inside, mut inside_from) = (false, third_at);
    let mut leaver: Option<usize> = None;
    let mut wants_change = v.change;
    let mut required: Option<(Id, Id, Vec<Id>)> = None;
    let mut previous: Option<(Vec3, replica::pose::Quat)> = None;
    let mut checks = 0;
    let mut overlap = 0;
    let mut stranger = v.stranger;
    let mut first_word: Option<i64> = None;
    let mut walks_in = v.walks_in.map(|(part, [_, to])| (part, to));
    // #9242: the crew whose way was walked into, since when somebody stands there, what was said and done about it.
    let mut way: Option<InWay> = None;
    let mut phases: BTreeMap<Id, String> = BTreeMap::new();
    // The nearest the one in the way ever came to one of the four, between their middles, µm.
    let mut nearest = i64::MAX;
    let mut stands_by = v.bystander;
    let mut carriers: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    // For whoever reads a stop: each crew's part, by the place it was staged for, and what became of it.
    let staged: BTreeMap<Id, &str> = labels
        .iter()
        .enumerate()
        .map(|(k, l)| (ids[&(k as u64 + 2)], l.as_str()))
        .collect();
    let mut cloth = None;
    let mut crews: BTreeMap<Id, String> = BTreeMap::new();
    let mut busy = true;
    let began = Instant::now();
    let mut unbalanced_from: Option<i64> = None;
    let mut lifted_at: Option<(Id, Vec3, usize)> = None;
    // #6503: the first part lifted, and where it lay.
    let mut first_lifted: Option<(Id, Vec3)> = None;
    // #9242: the ground of that kind it lay on, where one still to come is laid down to be raised.
    let mut goes_there = Vec::new();
    // What the build last said of a place it passes over (it says so only until its next piece of work), and what was
    // taken aside for it.
    let mut passed = String::new();
    let (mut was_down, mut edits) = (false, 0);
    let mut aside: Vec<Id> = Vec::new();
    // With `on_way`: what the build said of the held part and where its carriers stood then, and since when it says that
    // it waits for something that was taken aside already.
    let mut held: Option<(String, [Vec3; 6])> = None;
    let mut waits_for_moved: Option<i64> = None;
    // Those of the two inside whom the build asked aside (#11082), and those of them who said that they stay.
    let (mut asked, mut stay): (Vec<usize>, Vec<usize>) = Default::default();
    // Whether the build has named one of them in what it waits for.
    let mut said_who = false;
    // Whether the build has said why a part is kept in hand (#9242).
    let mut kept = false;
    while placed.len() != n || busy {
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&base, &tail, cursor)
            .unwrap()
            .unwrap();
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        let mut lifting = None;
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            let tick = match part.rest.get(&answers::TICK) {
                Some(Value::Uint(t)) => i64::try_from(*t).unwrap(),
                _ => world_tick(&w),
            };
            if reason.is_empty() {
                if tick - got_on > row.quiet {
                    row.quiet = tick - got_on;
                    row.quiet_at = last.clone();
                }
            } else {
                got_on = tick;
            }
            if inside {
                row.in_stock += (tick - inside_from).max(0);
            }
            inside_from = tick;
            let mut moved = false;
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(k) = bodies.iter().position(|b| *b == id) {
                        feet[k] = p.position;
                        moved = true;
                        // The one who proposes and a bystander do none of the work.
                        if (k < 4 || (k == 5 && leaver.is_some()))
                            && flat(feet[k], anchors[k]) >= 100_000
                        {
                            anchors[k] = feet[k];
                            got_on = tick;
                        }
                    }
                }
            }
            if !part.effects.is_empty() {
                structure
                    .check(copy.tree(), &part.effects)
                    .unwrap_or_else(|r| panic!("{last}: {r:?}"));
                copy.apply(&part).unwrap();
            }
            let t = copy.tree();
            for e in &part.effects {
                for ev in e.events.iter().flatten() {
                    match ev.name.as_str() {
                        "souls:activity-started" if e.envelope.node != parent => {
                            got_on = tick;
                            let Some(node) = t.handle(e.envelope.node).and_then(|h| t.node(h))
                            else {
                                continue;
                            };
                            let fields = node.fields();
                            if fields.get(&F_MEMBER_ACTIVITY) == Some(&parent.to_value()) {
                                let crew = replica::activity::Node::from_fields(fields).unwrap();
                                let Value::Array(load) = &fields[&F_LOAD] else {
                                    panic!("a carry's load")
                                };
                                let id = replica::effects::read_id(&load[0]).ok();
                                let part = id.and_then(|id| staged.get(&id));
                                if part == Some(&"cloth") {
                                    cloth = id.map(|id| (id, e.envelope.node));
                                }
                                let crew: Vec<Id> = crew.members.iter().map(|m| m.body).collect();
                                let who: Vec<_> = crew
                                    .iter()
                                    .map(|b| bodies.iter().position(|x| x == b).unwrap_or(9))
                                    .collect();
                                last = format!("{} taken by {who:?}", part.unwrap_or(&"a part"));
                                crews.insert(e.envelope.node, last.clone());
                                eprintln!("{name}: tick {} {last}", tick - row.from);
                                carriers.insert(e.envelope.node, crew);
                            }
                        }
                        "souls:carry-track" => {
                            got_on = tick;
                            let child = replica::effects::read_id(&ev.fields[&1]).unwrap();
                            let phase = match ev.fields.get(&3) {
                                Some(Value::Text(t)) => t.as_str().to_owned(),
                                other => format!("{other:?}"),
                            };
                            let of = crews.get(&child).map_or("a carry", String::as_str);
                            last = format!("{of}, {phase}");
                            eprintln!("{name}: tick {} {last}", tick - row.from);
                            if phase.contains("souls:lift") {
                                lifting = Some(child);
                            }
                            if phase == "souls:lifted"
                                && let Some(k) = carriers
                                    .get(&child)
                                    .and_then(|crew| crew.last())
                                    .and_then(|body| bodies.iter().position(|b| b == body))
                            {
                                lifted_at = Some((child, feet[k], k));
                            }
                            phases.insert(child, phase);
                        }
                        "souls:make-way" if stayers.is_some() && ev.fields.contains_key(&8) => {
                            let who = ev.fields.get(&3);
                            asked.extend([4, 5].into_iter().filter(|&k: &usize| {
                                who == Some(&bodies[k].to_value()) && !stay.contains(&k)
                            }));
                        }
                        "souls:activity-joined"
                        | "souls:activity-left"
                        | "souls:member-step"
                        | sim::activity::carry::grips::GRIPS => got_on = tick,
                        _ => {}
                    }
                }
            }
            let wait = t
                .handle(parent)
                .and_then(|h| t.node(h))
                .and_then(|p| p.fields().get(&F_MEMBER_WAIT).cloned());
            let now = match wait {
                Some(Value::Map(f)) => match (f.get(&2), f.get(&3)) {
                    (Some(Value::Bytes(name)), words) => {
                        let words = match words {
                            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                            _ => String::new(),
                        };
                        format!("{}: {words}", String::from_utf8_lossy(name))
                    }
                    _ => String::new(),
                },
                _ => String::new(),
            };
            if now != reason {
                eprintln!("{name}: tick {} waits {now:?}", tick - row.from);
                got_on = tick;
                said_since = (!now.is_empty()).then_some(tick);
                reason = now;
            }
            for (k, _) in slots.iter().enumerate() {
                let k = k as u64 + 1;
                match (in_slot(t, site, k), placed.get(&k)) {
                    (Some(id), None) => {
                        placed.insert(k, id);
                        last_place = tick;
                        got_on = tick;
                        let label = &slots[k as usize - 1].0;
                        eprintln!("{name}: tick {} {label} filled", tick - row.from);
                    }
                    (id, Some(was)) if id != Some(*was) => {
                        panic!("{} lost its part", slots[k as usize - 1].0)
                    }
                    _ => {}
                }
            }
            // A leave cannot free a required pair even for one tick.
            // Read the persisted grip and the actual slot at every sample.
            if let Some((a, load, holders)) = &required {
                use sim::activity::carry::{Load, SLOT, clear};
                let item = t.node(t.handle(*load).unwrap()).unwrap();
                let held = item.parent() == Some(*a);
                let at = item.place().unwrap();
                let pose = if held {
                    assert_eq!(item.slot(), Some(SLOT));
                    for id in [*a, parent] {
                        let members = replica::activity::Node::from_fields(
                            t.node(t.handle(id).unwrap()).unwrap().fields(),
                        )
                        .unwrap()
                        .members;
                        for &body in holders {
                            assert!(members.iter().any(|m| m.body == body));
                            let on = sim::slots::hands::on_load(t, body).unwrap();
                            assert_eq!((on.activity, on.load), (*a, *load));
                        }
                    }
                    let root = t.node(t.handle(*a).unwrap()).unwrap().place().unwrap();
                    (
                        root.position
                            .plus(root.orientation.rotate(at.position).unwrap())
                            .unwrap(),
                        root.orientation.then(at.orientation).unwrap(),
                    )
                } else {
                    assert_eq!(item.parent(), Some(w.ground));
                    assert_eq!(item.slot(), None);
                    (at.position, at.orientation)
                };
                let mut stock =
                    Load::of(content.get(plain(item.kind().as_str())).unwrap()).unwrap();
                stock.turn = replica::pose::Quat::IDENTITY;
                let center = pose.0.plus(pose.1.rotate(stock.middle).unwrap()).unwrap();
                stock.middle = Vec3::ZERO;
                let sample = (center, pose.1);
                if let Some((prior, q)) = previous
                    && center.y < prior.y
                {
                    let standard = replica::kinds::sizes::Build::STANDARD;
                    let stands: Vec<_> = holders
                        .iter()
                        .map(|&body| clear::Stands {
                            body,
                            feet: feet[bodies.iter().position(|&b| b == body).unwrap()],
                            radius: standard.size.radius_mm() * 1000,
                            height: standard.height_mm * 1000,
                        })
                        .collect();
                    for h in &stands {
                        overlap = overlap.max(clear::depth(&stock, sample, h).unwrap());
                    }
                    assert_eq!(
                        clear::meets(&stock, &[(prior, q), sample], &stands).unwrap(),
                        None,
                        "{tag} descent tick {tick}"
                    );
                    checks += 1;
                }
                previous = Some(sample);
                if !held {
                    assert!(checks > 0);
                    eprintln!(
                        "{tag} checked {checks} descending segments with maximum holder overlap {overlap} um"
                    );
                    required = None;
                }
            }
            row.places.0 = placed.len();
            if moved || !part.effects.is_empty() {
                inside = solid.iter().any(|(id, boxes)| {
                    let node = t.node(t.handle(*id).unwrap()).unwrap();
                    node.parent() == Some(w.ground)
                        && node.slot().is_none()
                        && node
                            .place()
                            .is_some_and(|p| feet.iter().any(|at| over(boxes, p, *at)))
                });
            }
        }
        let t = copy.tree();
        busy = carriers.keys().any(|c| t.handle(*c).is_some());
        let now = world_tick(&w);
        row.now = now;
        if reason.is_empty() && now - got_on > row.quiet {
            row.quiet = now - got_on;
            row.quiet_at = last.clone();
        }
        if v.no_rest && reason.starts_with("carry.unbalanced") {
            let since = *unbalanced_from.get_or_insert(now);
            if now - since >= 3_000_000 / TICK_US {
                break;
            }
        } else {
            unbalanced_from = None;
        }
        let stopped = now - last_place > STOPPED;
        if stopped || began.elapsed() > REAL_MOST {
            row.faults.push(format!(
                "{} with {} of {n} places filled, at {last}, waiting on {reason:?}, {:.0} s after the last place; feet (m from the plan) {}",
                if stopped {
                    "stopped"
                } else {
                    "out of real time"
                },
                placed.len(),
                (now - last_place) as f64 * TICK_US as f64 / 1e6,
                feet.iter()
                    .map(|p| {
                        let m = |a: i64, o: i64| (a / 1000 - o) as f64 / 1000.0;
                        format!("{:.1},{:.1}", m(p.x, x), m(p.z, z))
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
            break;
        }
        // What this variant changes on the way.
        if v.clears
            && first_lifted.is_none()
            && let Some((a, ..)) = lifted_at
        {
            let load = in_slot(t, a, sim::activity::carry::SLOT).expect("the part in its hands");
            let lay = sim::activity::carry::origin(t, load).expect("where the part lay");
            first_lifted = Some((load, lay.position));
            let from = frame_outline(lay.position, lay.orientation);
            goes_there = (frames_go(t, site, slots, round, (x, z)).into_iter())
                .filter(|q| sim::activity::carry::overlap(q, &from))
                .collect();
            if v.back_taken {
                // The middle of where it lay: at its foot a carrier would stand in that Soul's way.
                let middle = lay.orientation.rotate(v3(0, 1_829_000, 0)).unwrap();
                let at = lay.position.plus(middle).unwrap();
                hands[5].walk_to(w.ground, v3(at.x, 0, at.z));
            }
        }
        if reason.contains("is passed over") && reason.contains("would tip") {
            passed.clone_from(&reason);
        }
        if v.on_way && aside.is_empty() {
            if !reason.contains("passed over") && reason.contains("In the way: ") {
                held.get_or_insert_with(|| (reason.clone(), feet));
            }
            if let Some((said, stood)) = &held
                && let Some((a, ..)) = lifted_at
                && carriers.get(&a).is_some_and(|crew| {
                    (0..6)
                        .filter(|k| crew.contains(&bodies[*k]))
                        .any(|k| flat(feet[k], stood[k]) > 500_000)
                })
            {
                let (load, _) = first_lifted.expect("the part in its hands");
                assert!(in_hands(t, load).is_some(), "{name}: on its way");
                for thing in in_the_way(name, t, w.ground, said).1 {
                    let op = back_in_line(name, t, (w.ground, thing), round, (x, z));
                    edits += 20;
                    let got = super::member_bay::try_edit_from(
                        &w,
                        &socket,
                        author,
                        930 + edits,
                        &[op],
                        true,
                    );
                    eprintln!("{name}: {} is taken aside meanwhile: {got:?}", show(thing));
                    if got.kind == 1 {
                        aside.push(thing);
                        last_place = world_tick(&w);
                    } else {
                        assert_eq!(got.reason, "edit.would-bury", "{name}: {got:?}");
                    }
                }
            }
        }
        if v.on_way {
            let until = |id: &Id| reason.contains(&format!("until {} is moved", show(*id)));
            if aside.iter().any(until) {
                let since = *waits_for_moved.get_or_insert(now);
                let waited = now - since;
                assert!(waited <= 5_000_000 / TICK_US, "{name}: {reason}");
            } else {
                waits_for_moved = None;
            }
        }
        if v.clears
            && !passed.is_empty()
            && let Some((load, lay)) = first_lifted
            // The first time once it is out of the crew's hands; later it may stand in its place.
            && (was_down || in_hands(t, load).is_none())
        {
            let said = std::mem::take(&mut passed);
            if !was_down {
                was_down = true;
                let other = (v.back_taken, &goes_there[..]);
                put_down(name, t, (load, lay), (&bodies, &feet), other);
                if v.back_taken {
                    hands[5].walk_to(w.ground, point(-10_000, -5_500));
                }
            }
            // Taken aside meanwhile, it is not named once more.
            let still = match v.on_way && !aside.is_empty() {
                true => Vec::new(),
                false => named(name, t, w.ground, &said),
            };
            for thing in still {
                if aside.contains(&thing) {
                    continue;
                }
                // A frame the build laid aside itself is its own to take: nobody else moves it.
                if staged.get(&thing).is_some_and(|l| l.starts_with("frame")) {
                    eprintln!("{name}: {} is left to the build: {said}", show(thing));
                    continue;
                }
                let op = back_in_line(name, t, (w.ground, thing), round, (x, z));
                edits += 20;
                let got =
                    super::member_bay::try_edit_from(&w, &socket, author, 930 + edits, &[op], true);
                eprintln!(
                    "{name}: {} is taken aside: {} {}: {said}",
                    show(thing),
                    got.kind,
                    got.reason
                );
                if got.reason == "edit.would-bury" {
                    // Somebody stands there: once more when they have gone on.
                    passed.clone_from(&said);
                    continue;
                }
                assert_eq!(got.kind, 1, "{name}: the beam is taken aside: {got:?}");
                aside.push(thing);
                last_place = world_tick(&w);
            }
        }
        if v.first && !aside.is_empty() && !placed.is_empty() {
            eprintln!("{name}: its first place is filled");
            return;
        }
        if let Some(k) = fourth
            && world_since(&w, third_at) >= v.fourth_after
        {
            fourth = None;
            join(&mut hands[k]);
            last_place = world_tick(&w);
        }
        let asks = match (wants_change, v.walking) {
            (false, _) => None,
            (true, false) => lifting
                .filter(|_| !placed.is_empty())
                .and_then(|a| Some((a, carriers.get(&a)?.last()?)))
                .map(|(a, body)| {
                    let k = bodies.iter().position(|b| b == body);
                    (a, k.expect("one of the four"))
                }),
            (true, true) => lifted_at
                .filter(|(a, at, k)| {
                    placed.len() >= 4
                        && phases.get(a).is_some_and(|p| p == "souls:lifted")
                        && flat(feet[*k], *at) >= 1_000_000
                })
                .map(|(a, _, k)| (a, k)),
        };
        if let Some((a, k)) = asks {
            wants_change = false;
            eprintln!(
                "{name}: tick {} Soul {k} leaves with the part in its hands, a fifth joins",
                now - row.from
            );
            let holds = worldd::engine::holds_on(t, a).unwrap();
            required = Some((a, holds.load, holds.holds.iter().map(|g| g.body).collect()));
            hands[k].send("activity:leave", parent, BTreeMap::new());
            leaver = Some(k);
            join(&mut hands[5]);
        }
        if v.walks_in.is_some() {
            nearest = (0..4)
                .map(|k| flat(feet[k], feet[5]))
                .fold(nearest, i64::min);
        }
        if let Some((part, (dx, dz))) = walks_in
            && let Some((crew, _)) = phases
                .iter()
                .find(|(c, p)| p.as_str() == "souls:lifted" && crews[*c].starts_with(part))
        {
            walks_in = None;
            way = Some(InWay {
                crew: *crew,
                at: point(dx, dz),
                since: None,
                named: None,
                down: None,
                under: None,
                filled: placed.len(),
                gone: false,
            });
            eprintln!(
                "{name}: tick {} somebody walks into the way",
                now - row.from
            );
            hands[5].walk_to(w.ground, point(dx, dz));
        }
        if let Some(i) = way.as_mut() {
            if i.since.is_none() && flat(feet[5], i.at) <= sim::orders::ARRIVED {
                i.since = Some(now);
                eprintln!("{name}: tick {} somebody stands in the way", now - row.from);
            }
            let who = replica::world_model::show(bodies[5]);
            if i.named.is_none() && reason.contains(&who) {
                i.named = Some(now);
            }
            if i.under.is_none()
                && !i.gone
                && reason.contains("edit.would-bury")
                && reason.contains(&who)
            {
                i.under = Some(now);
            }
            // Set down, and the crew over: its hands are free. That may be only once nobody stands there any more.
            if i.down.is_none() && t.handle(i.crew).is_none() {
                i.down = Some((now, placed.len()));
                eprintln!("{name}: tick {} the crew is over", now - row.from);
            }
            if !i.gone && i.since.is_some_and(|t| now - t >= 60_000_000 / TICK_US) {
                i.gone = true;
                i.filled = placed.len() - i.filled;
                eprintln!(
                    "{name}: tick {} the one in the way goes: {i:?}",
                    now - row.from
                );
                hands[5].walk_to(w.ground, point(-10_000, -2_000));
            }
        }
        if stranger.is_some() && first_word.is_none() && !reason.is_empty() {
            first_word = Some(now);
        }
        if let Some((_, _, after)) = stranger
            && first_word.is_some_and(|t| now - t >= after * 1_000_000 / TICK_US)
        {
            stranger = None;
            eprintln!("{name}: told for {after} s, now {reason:?}: the stranger moves off");
            hands[5].walk_to(w.ground, point(-10_000, -2_000));
        }
        if stands_by && said_since.is_some_and(|t| now - t >= 15_000_000 / TICK_US) {
            stands_by = false;
            eprintln!("{name}: told {reason:?}, the bystander moves off");
            hands[5].walk_to(w.ground, point(-10_000, -2_000));
        }
        for k in asked.drain(..) {
            if !stay.contains(&k) {
                super::member_wait::says_it_stays(&mut hands[k], parent, name);
                stay.push(k);
                if let Some(at) = &mut stayers {
                    at[k - 4] = body_at(&w, bodies[k]);
                }
            }
        }
        said_who |= [4, 5].iter().any(|&k| reason.contains(&show(bodies[k])));
        kept |= reason.starts_with("member.part-not-left");
        if let Some(at) = stayers.filter(|_| now - row.from >= 120_000_000 / TICK_US) {
            stayers = None;
            for (at, k) in came.into_iter().flatten().zip([4, 5]) {
                eprintln!(
                    "{name}: Soul {k} inside: asked aside {}, {} mm from where it came to",
                    stay.contains(&k),
                    flat(at, feet[k]) / 1000
                );
            }
            if v.in_the_way && (stay.is_empty() || !said_who) {
                let what = format!("asked aside: {stay:?}, one of them named: {said_who}");
                row.faults.push(what);
            }
            // One whom nobody has asked steps aside for a walker as anybody does.
            if stay.iter().any(|&k| at[k - 4] != feet[k]) {
                row.faults
                    .push("one who said that it stays was moved".into());
            }
            if !reason.is_empty() && !said_who {
                row.faults
                    .push(format!("neither inside is named: {reason:?}"));
            }
            eprintln!(
                "{name}: tick {} the two inside go, {} places filled, the build says {reason:?}",
                now - row.from,
                placed.len()
            );
            hands[4].walk_to(w.ground, point(-10_000, -4_000));
            hands[5].walk_to(w.ground, point(-10_000, -2_000));
            // Nothing could be placed while they stood there: the build has its time from here.
            last_place = now;
        }
        pass(&w, Duration::from_millis(250));
    }
    if v.no_rest {
        assert!(
            row.faults.is_empty() && unbalanced_from.is_some(),
            "{name}: this layout no longer leaves a crew holding a part it cannot put down ({:?}, {} places): point \
             this check at one that does",
            row.faults,
            placed.len()
        );
        row.now = world_tick(&w);
        let meets = v.meets.map(|m| (m, author, socket.as_path()));
        no_rest(
            name,
            &w,
            &mut hands,
            &bodies,
            parent,
            carriers.keys().copied(),
            (v.back_taken, v.no_aside, meets),
        );
        return;
    }

    // Every joint the plan names, between the parts in its places.
    let t = copy.tree();
    let at: BTreeMap<Id, u64> = placed.iter().map(|(k, id)| (*id, *k)).collect();
    let pair = |a: u64, b: u64| (a.min(b), a.max(b));
    let mut asked = BTreeSet::new();
    let mut made = BTreeSet::new();
    for (k, (_, s)) in slots.iter().enumerate() {
        for j in s.get("joins").and_then(J::arr).unwrap_or_default() {
            asked.insert(pair(k as u64 + 1, number(slots, field(j, "to"))));
        }
    }
    for id in at.keys() {
        for e in t.links_at(*id) {
            let (ty, [a, b], ..) = t.link(e.link).unwrap();
            if structure.joint(ty.as_str())
                && let (Some(a), Some(b)) = (at.get(&a), at.get(&b))
            {
                made.insert(pair(*a, *b));
            }
        }
    }
    assert_eq!(asked.len(), joints, "the plan's joints");
    row.joints.0 = made.intersection(&asked).count();
    let short: Vec<&str> = (1..=n as u64)
        .filter(|k| !placed.contains_key(k))
        .map(|k| slots[k as usize - 1].0.as_str())
        .collect();
    if !short.is_empty() {
        row.faults.push(format!("empty: {}", short.join(", ")));
    }
    if row.joints.0 < joints {
        row.faults
            .push(format!("{} of {joints} joints", row.joints.0));
    }

    // Everybody still in leaves; the one who left on the way was answered by now.
    let last_in: Vec<usize> = (0..6)
        .filter(|k| *k != 4 && Some(*k) != leaver && (*k < 4 || leaver.is_some()))
        .filter(|k| Some(*k) != fourth)
        .collect();
    for k in &last_in {
        hands[*k].send("activity:leave", parent, BTreeMap::new());
    }
    let all: Vec<usize> = last_in.into_iter().chain(leaver).collect();
    row.leaves.1 = all.len();
    let from = world_tick(&w);
    while !all.iter().all(|k| answered(&hands[*k])) && world_tick(&w) - from < LEAVE_MOST {
        pass(&w, Duration::from_millis(250));
    }
    for k in all {
        if !answered(&hands[k]) {
            row.faults.push(format!("Soul {k}'s leave has no answer"));
            continue;
        }
        let got = socket_end(&mut hands[k].s);
        if got.kind == 1 {
            row.leaves.0 += 1;
            // #9201: the one who left with a part in its hands is walked clear. Its leave's answer says so, with how
            // far and that an order of its own ends it; the walk names its join as the cause.
            if Some(k) == leaver {
                let parts = logged_all(&w);
                let effects = || parts.iter().flat_map(|p| p.effects.iter());
                let said = effects()
                    .filter(|e| got.entries.contains(&e.envelope.sequence))
                    .flat_map(|e| e.events.iter().flatten())
                    .find(|ev| ev.name.as_str() == "souls:stepping-clear");
                let far = said.and_then(|ev| match ev.fields.get(&5) {
                    Some(Value::Uint(n)) => Some(*n),
                    _ => None,
                });
                let ends = said.is_some_and(|ev| {
                    matches!(ev.fields.get(&6), Some(Value::Text(t)) if t.as_str() == "souls:own-order-ends-it")
                });
                eprintln!("{name}: the leave's answer says a step clear of {far:?} µm");
                if !far.is_some_and(|n| n > 0 && n <= 8_000_000) || !ends {
                    row.faults.push(format!(
                        "Soul {k}'s leave does not say its step clear: {:?}",
                        said.map(|ev| &ev.fields)
                    ));
                }
                let entries = joined
                    .borrow()
                    .get(&hands[k].soul)
                    .cloned()
                    .unwrap_or_default();
                let cause = effects()
                    .find(|e| entries.contains(&e.envelope.sequence))
                    .map(|e| e.envelope.cause);
                let after = got.entries.iter().copied().max().unwrap_or(0);
                if cause.is_none()
                    || !effects().any(|e| {
                        e.envelope.sequence > after
                            && Some(e.envelope.cause) == cause
                            && e.events
                                .iter()
                                .flatten()
                                .any(|ev| ev.name.as_str() == "souls:stepping-clear")
                    })
                {
                    row.faults.push(format!(
                        "Soul {k}'s step clear does not name its join as the cause"
                    ));
                }
            }
        } else {
            row.faults.push(format!("Soul {k}'s leave: {got:?}"));
        }
    }
    row.now = world_tick(&w);
    if v.short {
        // The events say what the node said, and with four in nothing says that more are needed, whoever was busy.
        let parts = logged_all(&w);
        let events = parts.iter().flat_map(|p| p.effects.iter()).flat_map(|e| {
            let at = e.envelope.at;
            e.events.iter().flatten().map(move |ev| (at, ev))
        });
        let missing = Value::Bytes(b"member.crew-missing".to_vec());
        let (mut counts, mut busy) = (Vec::new(), 0);
        for (at, ev) in events.filter(|(_, ev)| ev.name.as_str() == "souls:member-waiting") {
            match ev.fields.get(&10) {
                Some(Value::Uint(n)) => counts.push((at / TICK_US, *n)),
                _ => busy += usize::from(ev.fields.get(&2) == Some(&missing)),
            }
        }
        eprintln!(
            "{name}: so many more, by tick: {counts:?}; all in at {third_at}; {busy} waits for a busy member"
        );
        // One by one; then the fourth is in and the third out before anything is done, so it is one still; then the first
        // leaves, and both are back.
        let said: Vec<u64> = counts.iter().map(|c| c.1).collect();
        assert_eq!(said, [3, 2, 1, 2, 1], "{name}");
        // The bay waits for a busy member once, which the shade never does.
        assert!(
            v.plan == SHADE || busy > 0,
            "{name}: nothing to compare with"
        );
        assert!(counts.iter().all(|c| c.0 <= third_at), "{name}");
    }
    if told.get() > 0 {
        eprintln!(
            "{name}: {} join(s) refused as together.too-far, each followed by the walk and one more join",
            told.get()
        );
    }
    // Put up, it is walked into as any other thing.
    if let Some(beside) = beside {
        let off = see(&mut hands[5]);
        if off >= beside {
            row.faults.push(format!(
                "a walk to the finished plan ends {} mm off, as beside it",
                off / 1000
            ));
        }
    }
    let moved = |at: [Vec3; 2]| (stay.iter()).any(|&k| at[k - 4] != body_at(&w, bodies[k]));
    if stayers.is_some_and(moved) {
        row.faults
            .push("one who said that it stays was moved".into());
    }
    if v.kept_in_hand && !kept {
        row.faults
            .push("nothing said why the part is kept in hand".into());
    }
    if v.walks_in.is_some() {
        eprintln!("{name}: {way:?}; the nearest {} mm", nearest / 1000);
        row.faults.extend(InWay::faults(way.as_ref()));
    }
    if row.quiet > QUIET_MOST {
        row.faults.push(format!(
            "stood still {:.1} s with no reason given, at {}",
            row.quiet as f64 * TICK_US as f64 / 1e6,
            row.quiet_at
        ));
    }
    assert!(row.faults.is_empty(), "{name}: {}", row.faults.join("; "));
    if v.plan == SHADE && v.stock == Stock::FromPlan {
        let (load, crew) = cloth.expect("the cloth and its crew");
        let (from, to) = held_turn(&w, load, crew);
        assert!(
            from.x * to.x + from.z * to.z < 0,
            "the cloth turned around, {from:?} to {to:?}"
        );
    }
}

/// The crew whose hands `load` is in, if any.
fn in_hands(t: &replica::tree::Tree, load: Id) -> Option<Id> {
    let n = t.node(t.handle(load)?)?;
    n.slot().and(n.parent())
}

/// #6503: what a build says lies in the way of a part, `reason`: as it says each, and those that lie on the ground. The
/// build says how many can carry each.
fn in_the_way<'a>(
    name: &str,
    t: &replica::tree::Tree,
    ground: Id,
    reason: &'a str,
) -> (Vec<&'a str>, Vec<Id>) {
    let words = reason
        .split_once("In the way: ")
        .unwrap_or_else(|| panic!("{name}: names nothing: {reason}"))
        .1;
    let words = words.split_once(". Whoever").expect("what can be done").0;
    let ids: Vec<&str> = words
        .split(", ")
        .map(|w| {
            w.strip_suffix(" (it takes 2 to carry it)")
                .unwrap_or_else(|| panic!("{name}: {words}"))
        })
        .collect();
    let things = t.children(t.handle(ground).unwrap()).unwrap();
    let on_ground = things.iter().map(|h| t.node(*h).unwrap().id());
    let lie = on_ground
        .filter(|i| ids.contains(&show(*i).as_str()))
        .collect();
    (ids, lie)
}

/// #6503: the things a build says it waits for, `reason`, before it goes back to a place it passes over, those that
/// still lie on the ground.
fn named(name: &str, t: &replica::tree::Tree, ground: Id, reason: &str) -> Vec<Id> {
    let (ids, lie) = in_the_way(name, t, ground, reason);
    let all = match ids[..] {
        [one] => format!("until {one} is moved or a member joins"),
        _ => format!("until one of {} is moved or a member joins", ids.join(", ")),
    };
    assert!(reason.contains(&all), "{name}: {reason}");
    lie
}

/// #6503: `thing`, a beam of the stock that lies off its listed point along its own length, laid back to it, for a plan
/// at `(x, z)` mm turned by `round`: there it is in nobody's way, as the other ways round show.
fn back_in_line(
    name: &str,
    t: &replica::tree::Tree,
    (ground, thing): (Id, Id),
    round: Quat,
    (x, z): (i64, i64),
) -> Op {
    let was = t.node(t.handle(thing).unwrap()).unwrap().place().unwrap();
    let at = was.position;
    let off = round
        .unrotate(v3(at.x - x * 1000, 0, at.z - z * 1000))
        .unwrap()
        .z;
    assert!((150_000..=250_000).contains(&off.abs()), "{name}: {off} µm");
    let back = round.rotate(v3(0, 0, -off)).unwrap();
    Op::Move {
        node: Ref::Node(thing),
        at: Spot {
            slot: None,
            position: v3(at.x + back.x, at.y, at.z + back.z),
            orientation: was.orientation,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        },
    }
}

/// The ground a frame covers that lies with its foot at `at`, turned as `q`: 0.61 m to either side of its middle along
/// its width, and its length on from its foot.
fn frame_outline(at: Vec3, q: Quat) -> sim::activity::carry::Quad {
    let corners = [(-610, 0), (610, 0), (610, 3_658), (-610, 3_658)];
    corners.map(|(x, y)| {
        let c = q.rotate(v3(x * 1000, y * 1000, 0)).unwrap();
        [at.x + c.x, at.z + c.z]
    })
}

/// #9242: the ground on which a frame is laid down to be raised at each place of `site` that still waits for one: its
/// foot at the place, and its length from there to the plan's front. The plan stands at (`x`, `z`) mm, turned as `round`.
fn frames_go(
    t: &replica::tree::Tree,
    site: Id,
    slots: &[(String, J)],
    round: Quat,
    (x, z): (i64, i64),
) -> Vec<sim::activity::carry::Quad> {
    let waits = |label: &str| {
        label.starts_with("frame") && in_slot(t, site, number(slots, label)).is_none()
    };
    // On its back, its top away from the plan's back.
    let lies = Quat::new(759_250_125, -759_250_125, 0, 0).unwrap();
    let q = round.then(lies).unwrap();
    (slots.iter().filter(|(label, _)| waits(label)))
        .map(|(_, place)| {
            let Some(J::Arr(at)) = place.get("at_mm") else {
                panic!("where it is: {place:?}")
            };
            let mm = |i: usize| match &at[i] {
                J::Int(v) => *v as i64 * 1000,
                v => panic!("{v:?}"),
            };
            let at = round.rotate(v3(mm(0), 0, mm(2))).unwrap();
            frame_outline(v3(x * 1000 + at.x, 0, z * 1000 + at.z), q)
        })
        .collect()
}

/// #6503: `load`, which lay at `lay`, was put down again: it lies on the ground where it lay, and nobody has a hand on
/// it. It lies at another place within a crew's lead with nobody in it where somebody has `taken` that ground, and where
/// a part that is still to come is laid down on it to be raised, `goes` (#9242): then clear of that.
fn put_down(
    name: &str,
    t: &replica::tree::Tree,
    (load, lay): (Id, Vec3),
    (bodies, feet): (&[Id; 6], &[Vec3; 6]),
    (taken, goes): (bool, &[sim::activity::carry::Quad]),
) {
    let n = t.node(t.handle(load).unwrap()).unwrap();
    let at = n.place().unwrap();
    let off = flat(at.position, lay);
    eprintln!(
        "{name}: the part is down {} mm from where it lay",
        off / 1000
    );
    assert!(n.slot().is_none(), "{name}");
    let lies = frame_outline(at.position, at.orientation);
    for ground in goes {
        let on = sim::activity::carry::overlap(ground, &lies);
        assert!(!on, "{name}: on the ground of a part still to come");
    }
    if taken || !goes.is_empty() {
        assert!((500_000..=8_000_000).contains(&off), "{name}: {off} µm");
        // Its outline, 0.61 m to either side of its middle along its width and its length on from its foot.
        let q = at.orientation;
        for (k, p) in feet.iter().enumerate() {
            let d = v3(p.x - at.position.x, 0, p.z - at.position.z);
            let along = |v: Vec3| {
                let v = q.rotate(v).unwrap();
                (i128::from(v.x) * i128::from(d.x) + i128::from(v.z) * i128::from(d.z)) / 1_000_000
            };
            let (x, y) = (along(v3(1_000_000, 0, 0)), along(v3(0, 1_000_000, 0)));
            let inside = x.abs() < 610_000 && (0..3_658_000).contains(&y);
            assert!(!inside, "{name}: Soul {k} stands in it, at {x}, {y} µm");
        }
    } else {
        assert!(off <= sim::activity::carry::ORIGIN_NEAR, "{name}: {off} µm");
    }
    for b in bodies {
        let on = sim::slots::hands::on_load(t, *b);
        assert!(on.is_none_or(|on| on.load != load), "{name}: a hand on it");
    }
}

/// #9356: the carriers of a part that cannot be put down ask to leave ([`Variant::no_rest`]).
fn no_rest(
    name: &str,
    w: &Seeded,
    hands: &mut [Hand; 6],
    bodies: &[Id; 6],
    parent: Id,
    crews: impl Iterator<Item = Id>,
    (back_taken, no_aside, meets): (bool, bool, Option<Met<'_>>),
) {
    use super::member_wait::leave_wire;
    use worldd::engine::{holds_on, steps::pending_member_leave_answers};
    let first = served_copy(w).0;
    let (child, held) = crews
        .filter_map(|a| Some((a, holds_on(first.tree(), a)?)))
        .find(|(a, h)| in_slot(first.tree(), *a, sim::activity::carry::SLOT) == Some(h.load))
        .expect("a crew with its part in its hands");
    let load = held.load;
    let holders: Vec<usize> = (0..4).filter(|k| held.of(bodies[*k]).is_some()).collect();
    assert_eq!(holders.len(), held.holds.len(), "{name}: {held:?}");
    assert!(holders.len() >= 2, "{name}: {held:?}");
    // Read from the served world: the holds as kept, both memberships, every hand, the part in the crew's slot and
    // where it is held; the crew's place and each carrier's feet, to the millimetre.
    let facts = |when: &str| {
        let copy = served_copy(w).0;
        let t = copy.tree();
        let node = |id: Id| t.node(t.handle(id).expect("a node")).expect("a node");
        let h = holds_on(t, child).unwrap_or_else(|| panic!("{name} {when}: no holds"));
        for k in &holders {
            let b = bodies[*k];
            for id in [parent, child] {
                let members = replica::activity::Node::from_fields(node(id).fields())
                    .unwrap()
                    .members;
                assert!(
                    members.iter().any(|m| m.body == b),
                    "{name} {when}: Soul {k} is out"
                );
            }
            let on = sim::slots::hands::on_load(t, b)
                .unwrap_or_else(|| panic!("{name} {when}: Soul {k} has no hand on the part"));
            assert_eq!(
                (on.activity, on.load, on.hands),
                (child, load, h.of(b).unwrap().needs()),
                "{name} {when}: Soul {k}"
            );
        }
        assert_eq!(
            in_slot(t, child, sim::activity::carry::SLOT),
            Some(load),
            "{name} {when}"
        );
        let part = node(load).place().unwrap();
        let crew = node(child).place().unwrap().position;
        let feet: Vec<Vec3> = holders.iter().map(|k| body_at(w, bodies[*k])).collect();
        (h, (part.position, part.orientation.parts()), crew, feet)
    };
    let said = || {
        let copy = served_copy(w).0;
        let t = copy.tree();
        // The build's node is gone once its last member has left.
        let Some(n) = t.handle(parent).and_then(|h| t.node(h)) else {
            return String::new();
        };
        match n.fields().get(&F_MEMBER_WAIT) {
            Some(Value::Map(m)) => match m.get(&2) {
                Some(Value::Bytes(s)) => String::from_utf8_lossy(s).into_owned(),
                _ => String::new(),
            },
            _ => String::new(),
        }
    };
    let before = facts("before");
    let lay = sim::activity::carry::origin(first.tree(), load)
        .unwrap_or_else(|| panic!("{name}: where the part lay is not kept"));
    let parked = || pending_member_leave_answers(served_copy(w).0.tree());
    let ends = |hand: &mut Hand| {
        let mut waits = 0;
        loop {
            let got = socket_answer(&mut hand.s);
            if got.kind != 3 {
                return (waits, got);
            }
            waits += 1;
        }
    };

    const LIFE: i64 = 120_000_000 / TICK_US;
    if let Some((meets, author, socket)) = meets {
        let n = before.3.len() as i64;
        let feet = before.3.iter().fold((0, 0), |a, p| (a.0 + p.x, a.1 + p.z));
        // Ahead of the carrier that leads the way back: the one nearer where the part lay, going on from the other.
        let (f0, f1) = (before.3[0], before.3[1]);
        let near = |p: Vec3| (p.x - lay.position.x).abs() + (p.z - lay.position.z).abs();
        let (lead, other) = if near(f0) <= near(f1) {
            (f0, f1)
        } else {
            (f1, f0)
        };
        let mid = if meets == Meets::Beside {
            v3(
                (feet.0 / n + lay.position.x) / 2,
                0,
                (feet.1 / n + lay.position.z) / 2,
            )
        } else {
            v3(
                lead.x + (lead.x - other.x) * 55 / 100,
                0,
                lead.z + (lead.z - other.z) * 55 / 100,
            )
        };
        eprintln!(
            "{name}: {meets:?}; the part lay at {:?}, its carriers stand at {:?}, half way is {mid:?}",
            lay.position, before.3
        );
        let mut thing = None;
        let rules = served_copy(w).1;
        let op = match meets {
            Meets::Soul | Meets::Beside => {
                hands[5].walk_to(w.ground, mid);
                let mut was = body_at(w, bodies[5]);
                for _ in 0..60 {
                    pass(w, Duration::from_secs(1));
                    let at = body_at(w, bodies[5]);
                    if at == was {
                        break;
                    }
                    was = at;
                }
                eprintln!("{name}: the Soul stands at {was:?}");
                None
            }
            Meets::Wall => Some(super::wall(w, mid.x, mid.z)),
            Meets::Same => {
                let t = first.tree();
                let kind = t.node(t.handle(load).unwrap()).unwrap().kind().clone();
                let mut op = super::wall(w, lay.position.x, lay.position.z);
                let Op::Place {
                    kind: k,
                    at,
                    fields,
                    ..
                } = &mut op
                else {
                    unreachable!()
                };
                *k = kind;
                at.orientation = lay.orientation;
                fields.clear();
                Some(op)
            }
            Meets::Across => {
                let off = 700_000;
                let mut op = on_ground(
                    w,
                    &rules,
                    "mars:deck_beam",
                    (lay.position.x + off, lay.position.z + off),
                );
                let Op::Place { at, .. } = &mut op else {
                    unreachable!()
                };
                at.orientation = Quat::from_yaw_mdeg(45_000).unwrap();
                Some(op)
            }
        };
        if let Some(op) = op {
            let got = super::member_bay::try_edit_from(w, socket, author, 900, &[op], true);
            eprintln!(
                "{name}: the thing is placed: {} {:?} {:?}",
                got.kind, got.reason, got.detail
            );
            thing = got.names.get(&1).copied();
            pass(w, Duration::from_secs(2));
        }
        // The solids of everything lying loose on the ground, and of the part wherever it is, in the ground's frame.
        let crossing = |when: &str| {
            let copy = served_copy(w).0;
            let t = copy.tree();
            let g = t.handle(w.ground).unwrap();
            let boxes = |h| {
                let n = t.node(h).unwrap();
                let at = n.place()?;
                let from = t.handle(n.parent()?)?;
                let frame = sim::ground::scene::xform_to(t, from, g).ok()?;
                let (p, q) = (
                    frame.point(at.position).ok()?,
                    frame.rot.then(at.orientation).ok()?,
                );
                replica::kinds::solid::now(n.fields(), p, q).ok()
            };
            let mine = boxes(t.handle(load).unwrap()).unwrap_or_default();
            let mut shared = Vec::new();
            let mut others = 0;
            for h in t.children(g).unwrap_or(&[]) {
                let n = t.node(*h).unwrap();
                if n.id() == load || n.slot().is_some() {
                    continue;
                }
                let Some(theirs) = boxes(*h) else { continue };
                others += theirs.len();
                for i in &mine {
                    for j in &theirs {
                        let band = i.y1.min(j.y1) - i.y0.max(j.y0);
                        if band > 0 && sim::activity::carry::overlap(&i.ring, &j.ring) {
                            shared.push((n.id(), n.kind().as_str().to_string(), band));
                        }
                    }
                }
            }
            eprintln!(
                "{name}: {when}: the part's {} solids (underside {:?}) against {others} solids loose on the ground: sharing volume {shared:?}",
                mine.len(),
                mine.iter().map(|b| b.y0).min()
            );
            shared.len()
        };
        crossing("before the leaves");
        let start = world_tick(w);
        let limit = (start + LIFE) * TICK_US;
        for hand in hands.iter_mut().take(4) {
            leave_wire(hand, parent, limit, false);
        }
        let mut told = BTreeSet::new();
        let mut gone: BTreeMap<usize, i64> = BTreeMap::new();
        let mut worst = 0;
        let mut last = String::new();
        let mut went = false;
        let mut stays = meets != Meets::Beside;
        while gone.len() < 4 && world_tick(w) < start + LIFE + 10_000_000 / TICK_US {
            pass(w, Duration::from_millis(500));
            if !stays {
                // Refused until the build has asked it to make room.
                let got = hands[5].act("activity:decline", parent, BTreeMap::new());
                stays = got.kind == 1;
            }
            if meets == Meets::Soul && !went && world_tick(w) - start >= 20_000_000 / TICK_US {
                went = true;
                eprintln!("{name}: the Soul goes, having heard {told:?}");
                hands[5].walk_to(w.ground, v3(mid.x - 8_000_000, 0, mid.z));
            }
            let rows = parked();
            for (k, body) in bodies.iter().enumerate().take(4) {
                if !gone.contains_key(&k) && !rows.iter().any(|r| r.body == *body) {
                    gone.insert(k, (world_tick(w) - start) * TICK_US / 1000);
                }
            }
            let why = said();
            if !why.is_empty() {
                told.insert(why);
            }
            let copy = served_copy(w).0;
            let t = copy.tree();
            let held = t.handle(child).is_some()
                && in_slot(t, child, sim::activity::carry::SLOT) == Some(load);
            let at = t
                .node(t.handle(load).unwrap())
                .unwrap()
                .place()
                .unwrap()
                .position;
            let line = format!(
                "{} feet {:?}",
                if held {
                    "held".to_string()
                } else {
                    format!("down at {at:?}")
                },
                holders
                    .iter()
                    .map(|k| {
                        let p = body_at(w, bodies[*k]);
                        (p.x / 1000, p.z / 1000)
                    })
                    .collect::<Vec<_>>()
            );
            if line != last {
                eprintln!(
                    "{name}: {} ms: {line}",
                    (world_tick(w) - start) * TICK_US / 1000
                );
                last = line;
            }
            worst = worst.max(crossing_quiet(w, load));
        }
        pass(w, Duration::from_secs(3));
        // With nobody waiting to leave, the crew carries the part aside, where it finds a place.
        let laid_aside = !no_aside && matches!(meets, Meets::Across | Meets::Wall);
        let holds = || {
            let copy = served_copy(w).0;
            let t = copy.tree();
            t.handle(child).is_some() && in_slot(t, child, sim::activity::carry::SLOT) == Some(load)
        };
        for _ in 0..60 {
            if !laid_aside || !holds() {
                break;
            }
            pass(w, Duration::from_millis(500));
        }
        let mut answers = BTreeMap::new();
        for (k, hand) in hands.iter_mut().enumerate().take(4) {
            match gone.get(&k) {
                None => eprintln!(
                    "{name}: Soul {k}'s leave NEVER ENDED within {} s",
                    LIFE * TICK_US / 1_000_000 + 10
                ),
                Some(ms) => {
                    let (waits, got) = ends(hand);
                    eprintln!(
                        "{name}: Soul {k} ({}) ended by {ms} ms after {waits} waits: {} {:?} {:?}",
                        if holders.contains(&k) {
                            "carrier"
                        } else {
                            "no hold"
                        },
                        got.kind,
                        got.reason,
                        got.detail
                    );
                    answers.insert(k, got);
                }
            }
        }
        let n = crossing("after");
        let copy = served_copy(w).0;
        let t = copy.tree();
        let held = t.handle(child).is_some()
            && in_slot(t, child, sim::activity::carry::SLOT) == Some(load);
        let node = t.node(t.handle(load).unwrap()).unwrap();
        let rests = node.place().unwrap();
        let on_ground = node.parent() == Some(w.ground) && node.slot().is_none();
        let off = (rests.position.x - lay.position.x)
            .abs()
            .max((rests.position.z - lay.position.z).abs());
        let hands_on: Vec<usize> = holders
            .iter()
            .copied()
            .filter(|k| sim::slots::hands::on_load(t, bodies[*k]).is_some())
            .collect();
        let moved: Vec<i64> = holders
            .iter()
            .zip(&before.3)
            .map(|(k, was)| {
                let at = body_at(w, bodies[*k]);
                (at.x - was.x).abs().max((at.z - was.z).abs()) / 1000
            })
            .collect();
        eprintln!(
            "{name}: RESULT leaves ended {}/4 {gone:?}; the part is {} at {:?} ({} mm from where it lay in plan, lay y {}); hands on it {hands_on:?}; carriers moved {moved:?} mm; shared volume now {n}, worst while watched {worst}; the thing {thing:?} at {:?}; the build said {told:?}",
            gone.len(),
            if held {
                "HELD by its crew"
            } else if on_ground {
                "on the ground"
            } else {
                "ELSEWHERE"
            },
            rests.position,
            off / 1000,
            lay.position.y,
            thing.map(|id| t
                .node(t.handle(id).unwrap())
                .unwrap()
                .place()
                .unwrap()
                .position),
        );
        assert_eq!(
            (gone.len(), n, worst),
            (4, 0, 0),
            "{name}: every leave ends and nothing shares volume"
        );
        let carried = matches!(meets, Meets::Same | Meets::Soul | Meets::Beside);
        for k in &holders {
            let got = &answers[k];
            if carried {
                assert_eq!(got.kind, 1, "{name}: Soul {k}: {got:?}");
            } else {
                assert_eq!(
                    (got.kind, got.reason.as_str()),
                    (2, "intent.expired"),
                    "{name}: {got:?}"
                );
            }
        }
        if carried {
            assert!(
                !held
                    && on_ground
                    && hands_on.is_empty()
                    && off <= sim::activity::carry::ORIGIN_NEAR,
                "{name}"
            );
            assert!(
                told.contains("member.leave-carried-back"),
                "{name}: {told:?}"
            );
        } else if laid_aside {
            assert!(
                !held
                    && on_ground
                    && hands_on.is_empty()
                    && off > sim::activity::carry::ORIGIN_NEAR,
                "{name}"
            );
            assert!(
                !told.contains("member.leave-carried-back"),
                "{name}: {told:?}"
            );
            for k in &holders {
                let said = &answers[k].detail;
                assert!(said.contains("(carry.unbalanced)"), "{name}: {said}");
            }
        } else {
            assert!(held && hands_on.len() == 2, "{name}");
            assert!(
                !told.contains("member.leave-carried-back"),
                "{name}: {told:?}"
            );
            for k in &holders {
                let said = &answers[k].detail;
                assert!(said.contains("(carry.unbalanced)"), "{name}: {said}");
            }
        }
        match meets {
            Meets::Same => assert!(
                rests.position.y > lay.position.y,
                "{name}: it rests on the other"
            ),
            Meets::Soul => {
                assert!(told.contains("edit.would-bury"), "{name}: {told:?}");
                assert!(went, "{name}: the leaves ended before the Soul went");
            }
            Meets::Beside => {
                assert!(told.contains("member.leave-way-held"), "{name}: {told:?}");
                assert!(stays, "{name}: it was asked to make room");
            }
            _ => {}
        }
        return;
    }
    if back_taken {
        // A Soul that never joined walks to where the part lay and stands there: no place to carry it back to.
        let spot = v3(lay.position.x, 0, lay.position.z);
        hands[5].walk_to(w.ground, spot);
        let (mut off, mut was) = (i64::MAX, body_at(w, bodies[5]));
        for _ in 0..60 {
            pass(w, Duration::from_secs(1));
            let at = body_at(w, bodies[5]);
            off = (at.x - spot.x).abs().max((at.z - spot.z).abs());
            if at == was && off <= 300_000 {
                break;
            }
            was = at;
        }
        assert!(
            off <= 300_000 && body_at(w, bodies[5]) == was,
            "{name}: the Soul stands still {off} µm from where the part lay"
        );
        pass(w, Duration::from_secs(2));
        let before = facts("with a Soul where the part lay");
        let near = |a: Vec3, b: Vec3| {
            (a.x - b.x)
                .abs()
                .max((a.y - b.y).abs())
                .max((a.z - b.z).abs())
                <= 1000
        };
        let same = |when: &str| {
            let now = facts(when);
            assert_eq!(
                (&now.0.load, &now.0.phase, &now.0.holds, &now.1),
                (&before.0.load, &before.0.phase, &before.0.holds, &before.1),
                "{name} {when}"
            );
            assert!(near(now.2, before.2), "{name} {when}: the crew moved");
            for (a, b) in now.3.iter().zip(&before.3) {
                assert!(near(*a, *b), "{name} {when}: feet {a:?}, were {b:?}");
            }
        };
        // 1. Everybody asks to leave, each request good for 120 s of the world's own time.
        let start = world_tick(w);
        let limit = (start + LIFE) * TICK_US;
        for hand in hands.iter_mut().take(4) {
            leave_wire(hand, parent, limit, false);
        }
        pass(w, Duration::from_millis(250));
        for k in (0..4).filter(|k| !holders.contains(k)) {
            let (_, got) = ends(&mut hands[k]);
            assert_eq!(
                got.kind, 1,
                "{name}: Soul {k} holds nothing and goes: {got:?}"
            );
        }
        // 2. The carriers wait: watched every 5 s to the tick before their requests run out.
        let mut samples = 0;
        while world_tick(w) < start + LIFE - 1 {
            let ticks = (start + LIFE - 1 - world_tick(w)).min(5_000_000 / TICK_US);
            pass(w, Duration::from_micros((ticks * TICK_US) as u64));
            same("while its carriers wait to leave");
            let rows = parked();
            for k in &holders {
                let mine = rows
                    .iter()
                    .filter(|r| r.body == bodies[*k] && r.request.sequence == hands[*k].sequence)
                    .count();
                assert_eq!(mine, 1, "{name}: Soul {k}'s leave is kept, once");
            }
            assert_eq!(rows.len(), holders.len(), "{name}");
            assert!(!said().is_empty(), "{name}: the build says why it waits");
            samples += 1;
        }
        eprintln!(
            "{name}: {samples} samples over {} s, hands, part and feet as before; the build says {:?}",
            (world_tick(w) - start) * TICK_US / 1_000_000,
            said()
        );
        // 3. The requests run out: a refusal that says what is still true, and nothing let go.
        pass(w, Duration::from_millis(50));
        assert_eq!(world_tick(w), start + LIFE);
        for k in &holders {
            let (waits, got) = ends(&mut hands[*k]);
            eprintln!(
                "{name}: Soul {k} was told it waits {waits} times, then {} {:?}",
                got.reason, got.detail
            );
            assert_eq!(
                (got.kind, got.reason.as_str()),
                (2, "intent.expired"),
                "{got:?}"
            );
            assert!(got.detail.contains("still hold its part"), "{got:?}");
            assert!(
                got.detail.contains("could not be put down in time ("),
                "{got:?}"
            );
            assert!(
                waits >= 12,
                "{name}: told every 10 s, {waits} times in 120 s"
            );
        }
        assert!(
            parked().is_empty(),
            "{name}: no leave is kept after its answer"
        );
        same("after the requests ran out");
        // 4. One asks again: the same wait, and its own cancel ends it. Still nothing let go.
        let k = holders[0];
        let again = world_tick(w);
        leave_wire(&mut hands[k], parent, (again + LIFE) * TICK_US, false);
        pass(w, Duration::from_millis(50));
        hands[k]
            .s
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        assert_eq!(
            socket_read(&mut hands[k].s).kind,
            3,
            "{name}: the second request waits"
        );
        pass(w, Duration::from_secs(10));
        assert_eq!(
            socket_read(&mut hands[k].s).kind,
            3,
            "{name}: and still waits"
        );
        let rows = parked();
        assert_eq!(rows.len(), 1, "{name}");
        assert_eq!(rows[0].request.sequence, hands[k].sequence, "{name}");
        same("while the second request waits");
        leave_wire(&mut hands[k], parent, (again + LIFE) * TICK_US, true);
        pass(w, Duration::from_millis(50));
        let mut got = vec![socket_end(&mut hands[k].s), socket_end(&mut hands[k].s)];
        got.sort_by_key(|g| g.kind);
        assert_eq!(got[0].kind, 1, "{name}: the cancel is taken: {got:?}");
        assert_eq!(
            (got[1].kind, got[1].reason.as_str()),
            (2, answers::STOPPED),
            "{name}: {got:?}"
        );
        assert!(parked().is_empty(), "{name}");
        pass(w, Duration::from_secs(5));
        same("after the second request was cancelled");
        eprintln!(
            "{name}: a second request waited 10 s and was cancelled; hands, part and feet as before"
        );
        return;
    }
    // 1. Everybody asks to leave, each request good for 120 s of the world's own time.
    let start = world_tick(w);
    let limit = (start + LIFE) * TICK_US;
    for hand in hands.iter_mut().take(4) {
        leave_wire(hand, parent, limit, false);
    }
    pass(w, Duration::from_millis(250));
    for k in (0..4).filter(|k| !holders.contains(k)) {
        let (_, got) = ends(&mut hands[k]);
        assert_eq!(
            got.kind, 1,
            "{name}: Soul {k} holds nothing and goes: {got:?}"
        );
    }
    // 2. The carriers wait while the crew carries the part back to where it lay: watched every second until no leave
    // is kept. Until the part is out of the crew's slot every hand is on it and both memberships stand ([`facts`]).
    let mut told = BTreeSet::new();
    while !parked().is_empty() {
        assert!(
            world_tick(w) < start + LIFE - 1,
            "{name}: the carriers still wait as their requests run out; the build said {told:?}"
        );
        pass(w, Duration::from_secs(1));
        let copy = served_copy(w).0;
        if in_slot(copy.tree(), child, sim::activity::carry::SLOT) == Some(load) {
            let now = facts("while it is carried back");
            assert_eq!(
                (&now.0.load, &now.0.holds),
                (&before.0.load, &before.0.holds),
                "{name}"
            );
        }
        let why = said();
        if !why.is_empty() {
            told.insert(why);
        }
    }
    let took = (world_tick(w) - start) * TICK_US / 1_000_000;
    // 3. Each carrier's leave is accepted: none ran out, none was refused.
    for k in &holders {
        let (waits, got) = ends(&mut hands[*k]);
        eprintln!(
            "{name}: Soul {k} was told it waits {waits} times, then left ({} {:?})",
            got.kind, got.reason
        );
        assert_eq!(got.kind, 1, "{name}: Soul {k}'s leave: {got:?}");
    }
    assert!(
        told.contains("member.leave-carried-back"),
        "{name}: the build says the part is carried back: {told:?}"
    );
    // 4. The part lies where it lay before it was taken up, in nobody's hands, and its carriers walked there.
    let copy = served_copy(w).0;
    let t = copy.tree();
    assert_ne!(
        in_slot(t, child, sim::activity::carry::SLOT),
        Some(load),
        "{name}: the part is still in its crew's slot"
    );
    let rests = t
        .node(t.handle(load).expect("the part"))
        .and_then(|n| n.place())
        .expect("the part's place");
    let off = (rests.position.x - lay.position.x)
        .abs()
        .max((rests.position.y - lay.position.y).abs())
        .max((rests.position.z - lay.position.z).abs());
    assert!(
        off <= sim::activity::carry::ORIGIN_NEAR,
        "{name}: the part rests {off} µm from where it lay ({:?}, lay at {:?})",
        rests.position,
        lay.position
    );
    let mut walked = Vec::new();
    for (k, was) in holders.iter().zip(&before.3) {
        let b = bodies[*k];
        assert!(
            sim::slots::hands::on_load(t, b).is_none(),
            "{name}: Soul {k} still has a hand on the part"
        );
        let at = body_at(w, b);
        walked.push(((at.x - was.x).abs().max((at.z - was.z).abs())) / 1000);
    }
    assert!(
        walked.iter().all(|mm| *mm >= 1_000) && walked.iter().any(|mm| *mm <= 4_500),
        "{name}: each carrier walked back with the part, one of them no farther than a crew is led: {walked:?} mm"
    );
    eprintln!(
        "{name}: carried back and put down {took} s after the leaves were asked; the part rests {off} µm from where \
         it lay; its carriers walked {walked:?} mm; the build said {told:?}"
    );
}

/// #9319: follow one load through the crew slot, from the lift to the release. A real
/// turn changes its axis. No carrier should face away from its own hold on arrival.
pub(super) fn held_turn(w: &Seeded, load: Id, crew: Id) -> (Vec3, Vec3) {
    use replica::effects::{Body, Change, TransferRec};
    use sim::activity::carry::{SLOT, grips};

    let mut feet = BTreeMap::new();
    let mut moves = BTreeMap::new();
    let mut slots = BTreeMap::new();
    let mut holds = BTreeMap::new();
    for p in logged_all(w) {
        if let (Some(Value::Uint(t)), Some(Value::Array(rows))) =
            (p.rest.get(&answers::TICK), p.rest.get(&answers::BODIES))
        {
            for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                feet.entry(id)
                    .or_insert_with(BTreeMap::new)
                    .insert(*t as i64, pose);
            }
        }
        for e in &p.effects {
            let tick = e.envelope.at / TICK_US;
            for ev in e
                .events
                .iter()
                .flatten()
                .filter(|ev| ev.name.as_str() == grips::GRIPS)
            {
                let h = grips::Holds::read(&Value::Map(ev.fields.clone())).unwrap();
                if h.load == load {
                    holds.insert(tick, h);
                }
            }
            match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. }) if *node == load => {
                    slots.insert(tick, *pose);
                }
                Body::Changes(cs) => {
                    for c in cs {
                        match &c.change {
                            Change::Motion(m) if m.node == crew => {
                                moves.insert(tick, m.pose);
                            }
                            Change::Reparent { node, pose, .. } if *node == load => {
                                slots.insert(tick, *pose);
                            }
                            _ => (),
                        }
                    }
                }
                _ => (),
            }
        }
    }
    let mut axes = Vec::new();
    let mut projections = 0;
    for (tick, node) in moves {
        let Some((_, slot)) = slots.range(..=tick).next_back() else {
            continue;
        };
        if slot.frame.node != crew || slot.frame.slot != Some(SLOT) {
            continue;
        }
        let axis = slot.orientation.rotate(Vec3::new(1_000_000, 0, 0)).unwrap();
        axes.push(node.orientation.rotate(axis).unwrap());
        let (_, h) = holds.range(..=tick).next_back().expect("recorded grips");
        if h.phase != grips::CARRY {
            continue;
        }
        for hold in &h.holds {
            // Unchanged bodies need no new restart row.
            let (_, body) = feet[&hold.body].range(..=tick).next_back().unwrap();
            let grip = slot
                .position
                .plus(slot.orientation.rotate(hold.at).unwrap())
                .unwrap();
            let target = node
                .position
                .plus(node.orientation.rotate(grip).unwrap())
                .unwrap();
            let d = target.minus(body.position).unwrap();
            let f = body.orientation.rotate(Vec3::new(1_000_000, 0, 0)).unwrap();
            let dot = f.x * d.x + f.z * d.z;
            assert!(
                dot > 0,
                "tick {tick} at {:?}, {} at {target:?}, forward {f:?}, projection {dot}",
                body.position,
                hold.grip
            );
            projections += 1;
        }
    }
    assert!(projections > 0, "saw the crew carrying its load");
    assert_eq!(holds.last_key_value().unwrap().1.phase, grips::RELEASED);
    (*axes.first().unwrap(), *axes.last().unwrap())
}

/// How many solids loose on the ground share volume with `load`, wherever it is: on the ground or in its crew's slot.
fn crossing_quiet(w: &Seeded, load: Id) -> usize {
    let copy = served_copy(w).0;
    let t = copy.tree();
    let g = t.handle(w.ground).unwrap();
    let boxes = |h| {
        let n = t.node(h).unwrap();
        let at = n.place()?;
        let from = t.handle(n.parent()?)?;
        let frame = sim::ground::scene::xform_to(t, from, g).ok()?;
        let (p, q) = (
            frame.point(at.position).ok()?,
            frame.rot.then(at.orientation).ok()?,
        );
        replica::kinds::solid::now(n.fields(), p, q).ok()
    };
    let mine = boxes(t.handle(load).unwrap()).unwrap_or_default();
    let mut shared = 0;
    for h in t.children(g).unwrap_or(&[]) {
        let n = t.node(*h).unwrap();
        if n.id() == load || n.slot().is_some() {
            continue;
        }
        let Some(theirs) = boxes(*h) else { continue };
        for i in &mine {
            for j in &theirs {
                let band = i.y1.min(j.y1) - i.y0.max(j.y0);
                if band > 0 && sim::activity::carry::overlap(&i.ring, &j.ring) {
                    shared += 1;
                }
            }
        }
    }
    shared
}

/// #9428: what a crew's way back meets, on the start whose frame cannot be put down where its crew stands. Each case
/// reads every 0.5 s that the frame shares volume with nothing loose on the ground, and that every leave ends.
fn way_back(name: &'static str, tag: &str, meets: Meets) {
    // One that finds no place back finds none aside either, but in the case that is about it.
    let v = Variant {
        stock: Stock::Off(200, 1),
        no_rest: true,
        meets: Some(meets),
        no_aside: matches!(meets, Meets::Across | Meets::Wall),
        ..PLAIN
    };
    run(name, tag, v);
}

/// #9242: a wall stands where the frame lay, and it would tip where its crew stands with it. While its carriers wait to
/// leave they hold, as with no place aside, and both requests run out; then the crew carries the frame aside and puts it
/// down there, its hands free.
#[test]
fn i9242_a_frame_that_would_tip_is_put_down_aside_once_nobody_waits_to_leave() {
    by_themselves();
    let v = Variant {
        stock: Stock::Off(200, 1),
        no_rest: true,
        meets: Some(Meets::Wall),
        ..PLAIN
    };
    run("a wall on the way back, room aside", "i9242w", v);
}

/// A part of the same kind lies exactly where the held one lay, as a second crew would find it: the crew carries its
/// frame back and puts it down on top of the other, and both carriers' leaves are accepted.
#[test]
fn i9428_a_frame_carried_back_to_a_place_a_like_frame_lies_on_rests_on_it() {
    way_back("a way back to a taken place", "i9428s", Meets::Same);
}

/// A beam lies across where the frame lay, off its middle: the frame would not rest there either, nor anywhere aside. No walk; the crew
/// holds with both hands on and each carrier's leave is refused at its own expiry.
#[test]
fn i9428_a_frame_is_not_carried_back_to_a_place_it_would_not_rest_on() {
    by_themselves();
    way_back("a way back to a beam across", "i9428a", Meets::Across);
}

/// A wall stands where the frame would come down, and there is no place aside: no walk, the crew holds, the leaves run
/// out.
#[test]
fn i9428_a_frame_is_not_carried_back_to_where_a_wall_stands() {
    by_themselves();
    way_back("a way back to a wall", "i9428w", Meets::Wall);
}

/// A Soul that never joined stands where the frame would come down. The crew holds and the leave's wait says so by
/// the rule's own name (`edit.would-bury`), never that the part is carried back. After 20 s the Soul goes: the crew
/// carries the frame back and both leaves are accepted.
#[test]
fn i9428_a_soul_on_the_old_place_is_said_and_the_frame_goes_back_once_it_has_gone() {
    way_back("a way back to a Soul", "i9428o", Meets::Soul);
}

/// A Soul stands beside the held frame, between its carriers, and says that it stays: the walk back does not get going
/// at first, and the wait says that the crew stands still on its way (`member.leave-way-held`). The crew goes on past
/// that Soul (#11082), lays the frame where it lay, and every leave is accepted.
#[test]
fn i9428_a_way_back_that_is_held_up_is_not_said_to_carry_the_part_back() {
    way_back("a way back held up", "i9428b", Meets::Beside);
}
