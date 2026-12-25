//! What an undo takes back of a thing that has changed since, and what it leaves and names ([`super::left`]): fact by
//! fact, and together where facts only make sense so.

use super::left::Since;
use super::tests::{W, facts, field, place, spot};
use super::*;
use replica::edit::{Op, Ref};
use replica::ids::Scope;
use replica::schedule::calls::{Call, Calls};
use replica::who_may::{F_ACCESS, F_OWNER};

const FIELD: u64 = 1;

fn soul() -> Actor {
    Actor::Soul(Id::new(Scope([0x50; 16]), 7).expect("an id"))
}

fn set(node: Id, field: u64, to: Value) -> Op {
    let node = Ref::Node(node);
    Op::Set { node, field, to }
}

fn moved(node: Id, x: i64) -> Op {
    let node = Ref::Node(node);
    let at = spot(x, None);
    Op::Move { node, at }
}

/// Where `node` stands in its parent, x.
fn x(w: &W, node: Id) -> Option<i64> {
    let t = w.live.tree();
    Some(t.node(t.handle(node)?)?.place()?.position.x)
}

fn text(t: &str) -> Value {
    Value::Text(Name::new(t).expect("a name"))
}

/// A Soul moves `node` to x.
fn carries(w: &mut W, node: Id, parent: Id, to: i64) {
    let pose = spot(to, None).pose(parent);
    let from = pose.frame;
    w.foreign_by(soul(), node, Change::Reparent { node, from, pose });
}

fn undo(w: &mut W) -> Reversed {
    w.undo(&mut |_, _| Ok(())).expect("undone")
}

/// What `r` left, and why.
fn whys(r: &Reversed) -> Vec<(Id, Fact, Why)> {
    r.stays.iter().map(|s| (s.thing, s.fact, s.why)).collect()
}

/// What stayed is named by the undo after the redo too, as often as it is asked, until it can be taken back: then it is.
#[test]
fn what_stayed_is_named_again_and_taken_back_once_it_can_be() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let key = w.puts(room, "souls:key", spot(8, None));
    let was = field(&w, cr, FIELD);
    w.edit(vec![set(cr, FIELD, Value::Uint(6)), moved(key, 5)], None);
    w.sets(cr, FIELD, Value::Uint(3));
    carries(&mut w, key, room, 7);
    let by = |actor| Why::Changed(Some(actor));
    let theirs = [
        (cr, Fact::Field(FIELD), by(Actor::World)),
        (key, Fact::Place, by(soul())),
    ];
    for _ in 0..3 {
        let mut named = whys(&undo(&mut w));
        named.sort_by_key(|(id, _, _)| *id != cr);
        assert_eq!(named, theirs);
        assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(3)));
        assert_eq!(facts(&w.redo().expect("redone")), []);
        assert_eq!(x(&w, key), Some(7));
    }
    w.sets(cr, FIELD, Value::Uint(6));
    assert_eq!(whys(&undo(&mut w)), theirs[1..]);
    assert_eq!(field(&w, cr, FIELD), was);
    assert_eq!(whys(&w.redo().expect("redone")), []);
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(6)));
}

/// One edit set a field and moved the thing; a Soul has set the field since. The move is taken back, the field stays as
/// the Soul left it, and the undo names it and whose doing it is. The redo does again what the undo did, no more.
#[test]
fn a_fact_somebody_changed_since_stays_and_the_others_of_the_edit_are_taken_back() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, key, _) = w.furnish(None);
    w.edit(vec![set(key, FIELD, Value::Uint(4))], None);
    w.edit(vec![set(cr, FIELD, Value::Uint(2)), moved(cr, 5)], None);
    let by = None;
    let (node, to) = (cr, Value::Uint(3));
    let change = Change::Set {
        node,
        field: FIELD,
        to,
        by,
    };
    w.foreign_by(soul(), cr, change);
    let r = undo(&mut w);
    assert_eq!(
        (x(&w, cr), field(&w, cr, FIELD)),
        (Some(2), Some(Value::Uint(3)))
    );
    let why: Vec<Why> = r.stays.iter().map(|s| s.why).collect();
    assert_eq!(facts(&r), [(cr, Fact::Field(FIELD))]);
    assert_eq!(why, [Why::Changed(Some(soul()))]);
    // What was before it is not shut.
    assert_eq!(facts(&undo(&mut w)), []);
    assert_eq!(field(&w, key, FIELD), Some(Value::Uint(0)));
    for _ in 0..2 {
        assert_eq!(facts(&w.redo().expect("redone")), []);
    }
    assert_eq!(
        (x(&w, cr), field(&w, cr, FIELD)),
        (Some(5), Some(Value::Uint(3)))
    );
}

/// Two edits of one thing, with a Soul's change between them: the newer is taken back to what the Soul left, and the
/// older has nothing of its own left to take back.
#[test]
fn two_edits_of_one_fact_with_a_souls_between_them() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    w.edit(vec![moved(cr, 5)], None);
    carries(&mut w, cr, room, 7);
    w.edit(vec![moved(cr, 9)], None);
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(7)));
    let r = undo(&mut w);
    assert_eq!(facts(&r), [(cr, Fact::Place)]);
    assert_eq!(r.stays[0].why, Why::Changed(Some(soul())));
    assert_eq!(x(&w, cr), Some(7));
    // With nobody's between them both are taken back.
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    for to in [5, 9] {
        w.edit(vec![moved(cr, to)], None);
    }
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(5)));
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(2)));
}

/// A thing an edit placed goes whatever was done to it where it stands, stays where somebody carried it, and stays with
/// something of somebody else's in it. One that was in it and is elsewhere by now stays there.
#[test]
fn a_placed_thing_goes_while_it_stands_where_it_was_put() {
    let start = || {
        let mut w = W::new(KEPT_MOST);
        let (room, _, _, _) = w.furnish(None);
        let of = super::tests::kind(&w.header, "souls:crate");
        let c = w.edit(vec![place(0, &of, Ref::Node(room), spot(-4, None))], None);
        (w, room, c.names[&0])
    };
    let (mut w, _, new) = start();
    w.sets(new, FIELD, Value::Uint(3));
    assert_eq!((facts(&undo(&mut w)), x(&w, new)), (vec![], None));
    let (mut w, room, new) = start();
    carries(&mut w, new, room, 7);
    assert_eq!(facts(&undo(&mut w)), [(new, Fact::Place)]);
    assert_eq!(x(&w, new), Some(7));
    // It keeps the room it stands in, which the edit before made.
    assert_eq!(facts(&undo(&mut w)), [(room, Fact::There)]);
    let (mut w, _, new) = start();
    let key = w.puts(new, "souls:key", spot(0, Some(1)));
    let r = undo(&mut w);
    assert_eq!(
        (facts(&r), r.stays[0].why),
        (vec![(new, Fact::There)], Why::Holds(key))
    );
    assert!(x(&w, new).is_some() && x(&w, key).is_some());
    // Gone altogether by now: there is nothing to take away, and what was changed of it is told.
    let (mut w, _, new) = start();
    w.edit(vec![moved(new, -5)], None);
    w.foreign_by(soul(), new, Change::Remove { node: new });
    let r = undo(&mut w);
    assert_eq!(
        (facts(&r), r.stays[0].why),
        (vec![(new, Fact::There)], Why::Gone)
    );
    assert_eq!(facts(&undo(&mut w)), []);
}

/// What was in a thing an edit placed and is elsewhere by now stays there, and is named.
#[test]
fn what_was_carried_out_of_a_placed_thing_stays() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let pose = spot(3, None).pose(w.root);
    // Out of the crate and the room, into the world.
    w.crosses(soul(), key, pose);
    let r = undo(&mut w);
    assert_eq!(facts(&r), [(key, Fact::Place)]);
    assert_eq!((x(&w, room), x(&w, cr), x(&w, key)), (None, None, Some(3)));
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert!(x(&w, cr).is_some());
}

/// What a line's thing says of itself while it runs one, by `n`.
fn runs(w: &W, n: usize) -> Value {
    let stop = w.root;
    let calls = (0..3).map(|station| Call { station, stop }).collect();
    let line = Calls {
        calls,
        next: Some(n),
        ..Calls::default()
    };
    line.to_value()
}

/// The place of a thing that goes from stop to stop by itself is taken back wherever it has come to, and so is its
/// placing, done again as well. Not while something was put on it since: refused, and taken back once that is off.
#[test]
fn the_place_of_a_thing_that_goes_by_itself_is_always_taken_back() {
    let drives = |w: &mut W, node: Id, room: Id, to: i64| {
        w.sets(node, F_CALLS, runs(w, to as usize % 3));
        w.sets(node, F_COURSE, Value::Uint(to as u64));
        let pose = spot(to, None).pose(room);
        let from = pose.frame;
        w.foreign(node, Change::Reparent { node, from, pose });
    };
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    drives(&mut w, cr, room, 11);
    w.edit(vec![set(key, FIELD, Value::Uint(4))], None);
    w.edit(vec![moved(cr, 5)], None);
    drives(&mut w, cr, room, 12);
    // Something in it that was there as the edit left it is no load of somebody else's.
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(11)));
    drives(&mut w, cr, room, 13);
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert_eq!(x(&w, cr), Some(5));
    drives(&mut w, cr, room, 14);
    w.crosses(soul(), key, spot(3, None).pose(room));
    let load = w.puts(cr, "souls:key", spot(0, Some(1)));
    let refused = w.undo(&mut |_, _| Ok(())).expect_err("a load is on it");
    assert_eq!(refused.name, "edit.in-use", "{refused:?}");
    // To take the load off first is an edit of the creator's too, which the next undo would take back.
    let next = format!("; next: {BY_HAND}");
    assert!(refused.detail.ends_with(&next), "{refused:?}");
    w.foreign(load, Change::Remove { node: load });
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(11)));
    assert_eq!(facts(&undo(&mut w)), []);
    assert_eq!(field(&w, key, FIELD), Some(Value::Uint(0)));
}

/// What a line drew along and let go of since stands where the world left it: that place is the world's too, until a Soul
/// takes the thing from there.
#[test]
fn the_place_where_a_line_let_go_of_a_thing_is_taken_back() {
    for carried in [false, true] {
        let mut w = W::new(KEPT_MOST);
        let (room, cr, _, _) = w.furnish(None);
        w.edit(vec![moved(cr, 5)], None);
        let line = runs(&w, 1);
        w.sets(cr, F_CALLS, line);
        let pose = spot(12, None).pose(room);
        let from = pose.frame;
        let node = cr;
        w.foreign(cr, Change::Reparent { node, from, pose });
        w.sets(cr, F_CALLS, Calls::default().to_value());
        if carried {
            carries(&mut w, cr, room, 20);
        }
        let stays = carried.then_some((cr, Fact::Place));
        assert_eq!(facts(&undo(&mut w)), Vec::from_iter(stays));
        assert_eq!(x(&w, cr), Some(if carried { 20 } else { 2 }));
    }
}

/// A thing that had a line once keeps an empty field for it; the course it was given since is its own, and comes back
/// with it. One that has a line still sets off anew.
#[test]
fn a_thing_that_had_a_line_once_keeps_its_course_when_its_removal_is_undone() {
    let empty = Calls::default().to_value();
    for (has_one, keeps) in [(false, true), (true, false)] {
        let mut w = W::new(KEPT_MOST);
        let (_, cr, _, _) = w.furnish(None);
        let calls = if has_one { runs(&w, 1) } else { empty.clone() };
        w.sets(cr, F_CALLS, calls);
        let own = Value::Map([(1, Value::Uint(7))].into());
        w.sets(cr, F_COURSE, own.clone());
        let node = Ref::Node(cr);
        w.edit(vec![Op::Remove { node }], None);
        assert_eq!(facts(&undo(&mut w)), []);
        assert_eq!(field(&w, cr, F_COURSE), keeps.then_some(own));
    }
}

/// Which entry a thing borrows goes with everything it has by it: once somebody has changed a state it has by the new
/// one, the old one does not come back under that state.
#[test]
fn the_entry_a_thing_borrows_goes_with_its_states() {
    use replica::tree::F_BORROWS;
    for theirs in [None, Some((40, Value::Uint(3)))] {
        let mut w = W::new(KEPT_MOST);
        let (_, cr, _, _) = w.furnish(None);
        w.edit(vec![set(cr, F_BORROWS, text("souls:crate"))], None);
        let both = vec![
            set(cr, F_BORROWS, text("souls:key")),
            set(cr, FIELD, Value::Uint(6)),
            moved(cr, 5),
        ];
        w.edit(both, None);
        if let Some((k, to)) = theirs.clone() {
            w.sets(cr, k, to);
        }
        let r = undo(&mut w);
        assert_eq!(x(&w, cr), Some(2), "its place is another matter");
        let now = (field(&w, cr, F_BORROWS), field(&w, cr, FIELD));
        match theirs {
            None => {
                assert_eq!(facts(&r), []);
                assert_eq!(now, (Some(text("souls:crate")), Some(Value::Uint(1))));
            }
            Some((k, _)) => {
                // Each fact of the edit that stays is named by itself, beside the one that was changed.
                let all: Vec<_> = r.stays.iter().map(|s| (s.thing, s.fact, s.why)).collect();
                let theirs = Why::Changed(Some(Actor::World));
                let want = [
                    (cr, Fact::Field(k), theirs),
                    (cr, Fact::Field(F_BORROWS), Why::With(cr)),
                    (cr, Fact::Field(FIELD), Why::With(cr)),
                ];
                assert_eq!(all, want);
                assert_eq!(now, (Some(text("souls:key")), Some(Value::Uint(6))));
            }
        }
    }
}

/// The places a thing has by the entry it borrows go with that entry: with something of somebody else's in one of them,
/// it keeps the entry.
#[test]
fn the_entry_a_thing_borrows_stays_while_something_put_there_since_is_in_it() {
    use replica::tree::F_BORROWS;
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    w.edit(vec![set(cr, F_BORROWS, text("souls:key"))], None);
    w.edit(vec![set(cr, F_BORROWS, text("souls:crate"))], None);
    w.crosses(soul(), key, spot(3, None).pose(room));
    let load = w.puts(cr, "souls:key", spot(0, Some(1)));
    let r = undo(&mut w);
    let why = (r.stays[0].fact, r.stays[0].why);
    assert_eq!(why, (Fact::Field(F_BORROWS), Why::Holds(load)));
    assert_eq!(field(&w, cr, F_BORROWS), Some(text("souls:crate")));
}

/// Who may use a thing goes with whose it is: given to somebody else since, it is not opened to everybody.
#[test]
fn who_may_use_a_thing_goes_with_whose_it_is() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let one = |n| Id::new(Scope([0x50; 16]), n).expect("an id").to_value();
    w.edit(
        vec![set(cr, F_OWNER, one(1)), set(cr, F_ACCESS, Value::Uint(1))],
        None,
    );
    w.edit(vec![set(cr, F_ACCESS, Value::Uint(2))], None);
    w.sets(cr, F_OWNER, one(2));
    let r = undo(&mut w);
    let whys: Vec<Why> = r.stays.iter().map(|s| s.why).collect();
    let [owner, access] = [F_OWNER, F_ACCESS].map(|k| (cr, Fact::Field(k)));
    assert_eq!(facts(&r), [owner, access]);
    let theirs = Why::Changed(Some(Actor::World));
    assert_eq!(whys, [theirs, Why::With(cr)]);
    assert_eq!(field(&w, cr, F_ACCESS), Some(Value::Uint(2)));
    assert_eq!(field(&w, cr, F_OWNER), Some(one(2)));
}

/// A thing one edit took out of a slot and the thing it put there instead take turns: while the new one stays, the old
/// one does not come back.
#[test]
fn things_that_take_turns_in_one_slot_go_together() {
    for changed in [false, true] {
        let mut w = W::new(KEPT_MOST);
        let (_, cr, key, _) = w.furnish(None);
        let of = super::tests::kind(&w.header, "souls:key");
        let node = Ref::Node(key);
        let new = place(0, &of, Ref::Node(cr), spot(0, Some(1)));
        let c = w.edit(vec![Op::Remove { node }, new], None);
        let new = c.names[&0];
        if changed {
            let pose = spot(9, Some(1)).pose(cr);
            let from = pose.frame;
            let node = new;
            w.foreign(node, Change::Reparent { node, from, pose });
        }
        let r = undo(&mut w);
        assert_eq!(
            (x(&w, new).is_some(), x(&w, key).is_some()),
            (changed, !changed)
        );
        match changed {
            false => assert_eq!(facts(&r), []),
            true => {
                let why: Vec<(Id, Why)> = r.stays.iter().map(|s| (s.thing, s.why)).collect();
                let theirs = Why::Changed(Some(Actor::World));
                assert_eq!(why, [(new, theirs), (key, Why::With(new))]);
            }
        }
    }
}

/// What an undo put beside its place stands at its place for the older edits, which are taken back as well, until
/// somebody moves it from there. A redo and the undo after it are of the place too.
#[test]
fn i10415_a_thing_put_beside_its_place_is_where_the_older_edit_put_it() {
    for carried in [false, true] {
        let mut w = W::new(KEPT_MOST);
        let (room, cr, key, _) = w.furnish(None);
        let first = x(&w, cr);
        w.edit(vec![moved(cr, 5)], None);
        w.edit(vec![moved(cr, 9)], None);
        let [from, at] = [5, 6].map(|x| spot(x, None).pose(room).position);
        let asides = Asides::from([(cr, Aside { from, at, by: key })]);
        let beside = |w: &mut W| {
            let r = w.turn(false, &asides).expect("undone");
            assert_eq!((facts(&r), &r.beside, x(w, cr)), (vec![], &asides, Some(6)));
        };
        beside(&mut w);
        assert_eq!(facts(&w.redo().expect("redone")), []);
        assert_eq!(x(&w, cr), Some(9));
        // Where nothing is in its way any more it goes to its place.
        assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(5)));
        assert_eq!(facts(&w.redo().expect("redone")), []);
        beside(&mut w);
        let (stays, to) = match carried {
            false => (vec![], first),
            true => {
                carries(&mut w, cr, room, 7);
                (vec![(cr, Fact::Place)], Some(7))
            }
        };
        assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (stays, to));
    }
}

/// One that the creator moved from where an undo put it, and that stands there again once that is taken back, is still
/// where the older edit put it.
#[test]
fn i10415_a_spot_beside_its_place_is_known_as_long_as_an_edit_names_the_thing() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let first = x(&w, cr);
    w.edit(vec![moved(cr, 5)], None);
    w.edit(vec![moved(cr, 9)], None);
    let [from, at] = [5, 6].map(|x| spot(x, None).pose(room).position);
    let asides = Asides::from([(cr, Aside { from, at, by: key })]);
    w.turn(false, &asides).expect("undone");
    w.edit(vec![moved(cr, 8)], None);
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(6)));
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(6)));
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], first));
}

/// One that an undo put beside a place that was itself beside another stands for both: the older edit takes it back.
#[test]
fn i10415_one_put_beside_its_place_twice_is_where_the_older_edit_put_it() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let first = x(&w, cr);
    let beside = |w: &mut W, from: i64, at: i64| {
        let of = |x| spot(x, None).pose(room).position;
        let (from, at) = (of(from), of(at));
        let r = w.turn(false, &Asides::from([(cr, Aside { from, at, by: key })]));
        facts(&r.expect("undone"))
    };
    w.edit(vec![moved(cr, 5)], None);
    w.edit(vec![moved(cr, 9)], None);
    assert_eq!((beside(&mut w, 5, 6), x(&w, cr)), (vec![], Some(6)));
    w.edit(vec![moved(cr, 8)], None);
    assert_eq!((beside(&mut w, 6, 7), x(&w, cr)), (vec![], Some(7)));
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert_eq!(x(&w, cr), Some(8));
    assert_eq!((beside(&mut w, 6, 7), x(&w, cr)), (vec![], Some(7)));
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], first));
    // The redo of that leaves it where the edit put it, and the undo after is as this one.
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], first));
}

/// What has something else in its place and no other spot stays as it is, with what stands there, and the rest is taken
/// back, and the edits before. The undo after a redo asks for it again.
#[test]
fn i10415_what_has_no_other_spot_stays_and_the_rest_is_taken_back() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let key = w.puts(room, "souls:key", spot(8, None));
    let (first, was) = (x(&w, cr), field(&w, cr, FIELD));
    w.edit(vec![moved(cr, 4)], None);
    let node = Ref::Node(key);
    let edit = vec![
        moved(cr, 9),
        set(cr, FIELD, Value::Uint(6)),
        Op::Remove { node },
    ];
    w.edit(edit, None);
    let by = Id::new(Scope([0x61; 16]), 1).expect("an id");
    let of = |ids: &[Id]| Held {
        places: ids.iter().map(|id| (*id, Some(by))).collect(),
        ..Held::default()
    };
    let taken = |id, fact| (id, fact, Why::Taken(Some(by)));
    // The crate stays where it is, and the key away.
    let r = w.leaves(false, &of(&[cr, key])).expect("undone");
    let mut named = whys(&r);
    named.sort_by_key(|(id, _, _)| *id != cr);
    let both = [taken(cr, Fact::Place), taken(key, Fact::There)];
    assert_eq!(named, both);
    assert_eq!((x(&w, cr), x(&w, key)), (Some(9), None));
    assert_eq!(field(&w, cr, FIELD), was);
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert_eq!(field(&w, cr, FIELD), Some(Value::Uint(6)));
    // One of them fits by then.
    let r = w.leaves(false, &of(&[cr])).expect("undone again");
    assert_eq!(whys(&r), [taken(cr, Fact::Place)]);
    assert_eq!((x(&w, cr), x(&w, key)), (Some(9), Some(8)));
    assert_eq!(facts(&w.redo().expect("redone")), []);
    assert_eq!(facts(&undo(&mut w)), []);
    assert_eq!((x(&w, cr), x(&w, key)), (Some(4), Some(8)));
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], first));
}

/// What was in one that is not brought back is not back either, and is named with it. So the older edit of the one that
/// stayed says what is so of it.
#[test]
fn i10415_what_was_in_one_that_is_not_back_goes_with_it() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, key, _) = w.furnish(None);
    w.edit(vec![moved(cr, 4)], None);
    let node = Ref::Node(cr);
    w.edit(vec![Op::Remove { node }], None);
    let held = Held {
        places: [(cr, None)].into(),
        ..Held::default()
    };
    let r = w.leaves(false, &held).expect("undone");
    let mut named = whys(&r);
    named.sort_by_key(|(id, _, _)| *id != cr);
    let both = [
        (cr, Fact::There, Why::Taken(None)),
        (key, Fact::There, Why::With(cr)),
    ];
    assert_eq!(named, both);
    assert_eq!((x(&w, cr), x(&w, key)), (None, None));
    assert_eq!(whys(&undo(&mut w)), [(cr, Fact::There, Why::Gone)]);
}

/// The shape of a thing that would stand through another so stays, and its other fields go back.
#[test]
fn i10415_a_shape_that_would_stand_through_another_stays() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let solids = replica::select::F_SOLIDS;
    let row = |half: u64| {
        let row = [0, 0, half, half, 0, 0, 500].map(Value::Uint);
        Value::Array(vec![Value::Array(row.to_vec())])
    };
    w.edit(vec![set(cr, solids, row(400))], None);
    let was = field(&w, cr, FIELD);
    let smaller = [set(cr, solids, row(100)), set(cr, FIELD, Value::Uint(6))];
    w.edit(smaller.into(), None);
    let held = Held {
        shapes: [(cr, None)].into(),
        ..Held::default()
    };
    let r = w.leaves(false, &held).expect("undone");
    assert_eq!(whys(&r), [(cr, Fact::Field(solids), Why::Taken(None))]);
    assert_eq!(field(&w, cr, solids), Some(row(100)));
    assert_eq!(field(&w, cr, FIELD), was);
}

/// Who changed a fact is said of the fact that reads otherwise than the edit left it. Somebody's change of another from
/// before the edit is no reason, and nobody is named for it.
#[test]
fn a_change_from_before_the_edit_is_nobodys_reason() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let one = |n| Id::new(Scope([0x50; 16]), n).expect("an id").to_value();
    w.edit(vec![set(cr, F_OWNER, one(1))], None);
    let (node, field, to, by) = (cr, F_ACCESS, Value::Uint(1), None);
    let change = Change::Set {
        node,
        field,
        to,
        by,
    };
    w.foreign_by(soul(), cr, change);
    w.edit(vec![set(cr, F_ACCESS, Value::Uint(2))], None);
    w.sets(cr, F_OWNER, one(2));
    let whys: Vec<_> = undo(&mut w).stays.iter().map(|s| (s.fact, s.why)).collect();
    let owner = (Fact::Field(F_OWNER), Why::Changed(Some(Actor::World)));
    assert_eq!(whys, [owner, (Fact::Field(F_ACCESS), Why::With(cr))]);
}

/// A link the edit made stays with what it wrote on the link's end, once somebody has changed that, and is named by itself
/// as what joins the thing.
#[test]
fn a_link_stays_with_what_somebody_changed_on_its_end_and_is_named() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let link = Op::Link {
        name: 0,
        ty: Name::new("test:near").expect("a name"),
        ends: [Ref::Node(cr), Ref::Node(room)],
        owner: End::First,
        field: 0,
        row: Vec::new(),
        door: None,
        bare: true,
    };
    let c = w.edit(vec![link, set(cr, FIELD, Value::Uint(6))], None);
    w.sets(cr, FIELD, Value::Uint(3));
    let r = undo(&mut w);
    let all: Vec<_> = r.stays.iter().map(|s| (s.thing, s.fact, s.why)).collect();
    let theirs = Why::Changed(Some(Actor::World));
    let want = [
        (cr, Fact::Field(FIELD), theirs),
        (cr, Fact::Join, Why::With(cr)),
    ];
    assert_eq!(all, want);
    assert!(w.live.tree().link(c.names[&0]).is_some());
}

const APART: i64 = 12_000_000;

/// `n` crates in a row in the room, the others behind the first, as a line that stands at a stop says it of them.
fn in_a_row(n: i64) -> (W, Id, Vec<Id>) {
    let mut w = W::new(KEPT_MOST);
    let (room, _, _, _) = w.furnish(None);
    let all: Vec<Id> = (0..n)
        .map(|k| w.puts(room, "souls:crate", spot(-k * APART, None)))
        .collect();
    says(&mut w, &all, Some(0));
    (w, room, all)
}

/// A line of `all` stands at its stop `at`, or is on its way.
fn says(w: &mut W, all: &[Id], at: Option<usize>) {
    for (k, id) in all.iter().enumerate() {
        let calls = Calls::read(&runs(w, 1)).expect("a line's calls");
        let behind = (k > 0).then_some(all[0]);
        let calls = Calls {
            at,
            behind,
            ..calls
        };
        w.sets(*id, F_CALLS, calls.to_value());
    }
}

/// The world puts `node` down at `to`.
fn put_down(w: &mut W, node: Id, room: Id, to: i64) {
    let pose = spot(to, None).pose(room);
    let from = pose.frame;
    w.foreign(node, Change::Reparent { node, from, pose });
}

/// The last of a line that was moved aside is put back behind the others where they stand as they did, else it stays and
/// is named with the first: on its way by itself it would stop them for good. The redo is the same.
#[test]
fn what_went_behind_another_is_put_back_only_where_it_goes_with_it() {
    // On its way; at another stop; and at the one it stood at.
    for (at, stood) in [(None, 0), (Some(1), 50_000_000), (Some(0), 0)] {
        let (mut w, room, all) = in_a_row(3);
        let last = all[2];
        let aside = 7 * APART;
        w.edit(vec![moved(last, aside)], None);
        w.sets(last, F_CALLS, Calls::default().to_value());
        says(&mut w, &all[..2], at);
        for (k, id) in all[..2].iter().enumerate() {
            put_down(&mut w, *id, room, stood - k as i64 * APART);
        }
        let named = whys(&undo(&mut w));
        let with = at == Some(0);
        let gone_on = (last, Fact::Place, Why::GoneOn(all[0]));
        assert_eq!(named, Vec::from_iter((!with).then_some(gone_on)));
        let to = if with { -2 * APART } else { aside };
        assert_eq!(x(&w, last), Some(to));
        // Where the edit put it, it stands in nobody's way, whether they have gone on or not.
        let those = if with { &all[..] } else { &all[..2] };
        says(&mut w, those, None);
        assert_eq!(facts(&w.redo().expect("redone")), []);
        assert_eq!(x(&w, last), Some(aside));
        w.sets(last, F_CALLS, Calls::default().to_value());
        assert_eq!(whys(&undo(&mut w)), [gone_on]);
        assert_eq!(x(&w, last), Some(aside));
    }
}

/// One that was moved a little goes with the others again. They have gone on with it, so it stays with them, and is
/// said to go behind the first, not to have been left.
#[test]
fn what_goes_behind_the_same_one_again_stays_with_it_and_is_said_to() {
    let (mut w, _, all) = in_a_row(3);
    let (last, to) = (all[2], -2 * APART - 500_000);
    w.edit(vec![moved(last, to)], None);
    says(&mut w, &all, None);
    let behind = (last, Fact::Place, Why::Behind(all[0]));
    assert_eq!(whys(&undo(&mut w)), [behind]);
    assert_eq!(x(&w, last), Some(to));
}

/// One that was taken away has to be somewhere: it is back where it stood, and named where it goes with the others no
/// more: gone on, or gone altogether. So does the undo after the redo.
#[test]
fn what_went_behind_another_is_back_when_its_removal_is_undone_and_named() {
    for (at, first_is_gone) in [
        (None, false),
        (Some(0), false),
        (Some(1), false),
        (None, true),
    ] {
        let (mut w, room, all) = in_a_row(3);
        let node = Ref::Node(all[2]);
        w.edit(vec![Op::Remove { node }], None);
        says(&mut w, &all[..2], at);
        for (k, id) in all[..2].iter().enumerate().filter(|_| at == Some(1)) {
            put_down(&mut w, *id, room, 50_000_000 - k as i64 * APART);
        }
        if first_is_gone {
            let node = all[0];
            w.foreign(node, Change::Remove { node });
        }
        let gone_on = (all[2], Fact::There, Why::GoneOn(all[0]));
        let named = Vec::from_iter((at != Some(0)).then_some(gone_on));
        for _ in 0..2 {
            assert_eq!(whys(&undo(&mut w)), named);
            assert_eq!(x(&w, all[2]), Some(-2 * APART));
            // By itself it goes behind nothing, once the world has seen that.
            if at.is_none() {
                w.sets(all[2], F_CALLS, Calls::default().to_value());
            }
            assert_eq!(facts(&w.redo().expect("redone")), []);
            assert_eq!(x(&w, all[2]), None);
        }
    }
}

/// The first is put back where it stood; those that were let go of elsewhere are named. Two that are moved together go
/// back together, on their way or not.
#[test]
fn the_first_of_a_row_is_put_back_and_those_that_stand_elsewhere_are_named() {
    let (mut w, room, all) = in_a_row(3);
    w.edit(vec![moved(all[0], 7 * APART)], None);
    says(&mut w, &all[..1], None);
    for id in &all[1..] {
        w.sets(*id, F_CALLS, Calls::default().to_value());
        put_down(&mut w, *id, room, 90_000_000);
    }
    let r = undo(&mut w);
    assert_eq!(x(&w, all[0]), Some(0));
    let named: Vec<_> = r.stays.iter().map(|s| (s.thing, s.why)).collect();
    let mut want = [all[1], all[2]].map(|id| (id, Why::GoneOn(all[0])));
    want.sort_by_key(|(id, _)| *id);
    assert_eq!(named, want);
    let (mut w, _, all) = in_a_row(3);
    let to = |(k, id): (usize, &Id)| moved(*id, (9 - k as i64) * APART);
    w.edit(all.iter().enumerate().map(to).collect(), None);
    says(&mut w, &all, None);
    assert_eq!(facts(&undo(&mut w)), []);
    assert_eq!(x(&w, all[2]), Some(-2 * APART));
}

/// A thing with a line that stands where the undo would put it already is written nothing; the redo puts it where the
/// edit had put it all the same.
#[test]
fn a_thing_with_a_line_that_stood_there_already_is_moved_again_by_the_redo() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, _, _) = w.furnish(None);
    let line = runs(&w, 1);
    w.sets(cr, F_CALLS, line);
    w.edit(vec![moved(cr, 5)], None);
    put_down(&mut w, cr, room, 2);
    for _ in 0..2 {
        assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], Some(2)));
        assert_eq!(facts(&w.redo().expect("redone")), []);
        assert_eq!(x(&w, cr), Some(5));
        put_down(&mut w, cr, room, 2);
    }
}

/// What was not for everyone when the edit was made is known as such to its undo, and to the redo of that.
#[test]
fn what_an_edit_named_that_is_not_for_everyone_is_kept_with_it() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let before = Before::of(w.live.tree(), [cr, key]);
    let tree = w.live.tree();
    let shut = |_: &Tree, id: Id| id == cr;
    let all = [room, cr, key];
    let only = BTreeSet::from([key]);
    assert_eq!(unshown(all, &before, tree, &shut), only);
    assert!(unshown(all, &before, tree, &|_, _| false).is_empty());
    let before = before.closing(tree, &shut);
    w.foreign(cr, Change::Remove { node: cr });
    let now = unshown(all, &before, w.live.tree(), &|_, _| false);
    assert_eq!(now, only);
}

/// One that its tick has no room for is refused in words that lead on: it changes nothing, and is done when it is asked
/// again.
#[test]
fn i10422_an_undo_its_tick_has_no_room_for_is_done_when_it_is_asked_again() {
    let mut w = W::new(KEPT_MOST);
    let (_, cr, _, _) = w.furnish(None);
    let first = x(&w, cr);
    w.edit(vec![moved(cr, 5)], None);
    crate::commit::open_room(10);
    let no = w.undo(&mut |_, _| Ok(())).expect_err("no room");
    println!("{}", no.detail);
    assert_eq!((no.name, x(&w, cr)), ("undo.conflict", Some(5)));
    let next = format!("; next: ask again; if it is refused as before, {BY_HAND}");
    assert!(no.detail.contains("room for") && no.detail.ends_with(&next));
    crate::commit::open_room(crate::commit::TICK_PARTS_MOST);
    assert_eq!((facts(&undo(&mut w)), x(&w, cr)), (vec![], first));
}

/// A history keeps who changed what of the things its edits name, and of no other: nothing once it names none.
#[test]
fn a_history_watches_the_things_its_edits_name_and_no_others() {
    let mut w = W::new(KEPT_MOST);
    let (room, cr, key, _) = w.furnish(None);
    let watched = |w: &W| w.history.since.watched();
    assert_eq!(watched(&w), 3, "the room, the crate and the key");
    let other = w.puts(room, "souls:key", spot(8, None));
    w.sets(other, FIELD, Value::Uint(1));
    w.edit(vec![set(other, FIELD, Value::Uint(2))], None);
    assert_eq!(watched(&w), 4);
    undo(&mut w);
    w.edit(vec![set(cr, FIELD, Value::Uint(2))], None);
    assert_eq!(watched(&w), 3, "a new edit ends the redo");
    w.edit(vec![set(key, FIELD, Value::Uint(2))], None);
    for b in std::mem::take(&mut w.history.done) {
        w.history.since.forget(b.told_of());
    }
    assert_eq!(watched(&w), 0);
    let mut since = Since::default();
    since.watch([cr, cr]);
    since.forget([cr]);
    assert_eq!(since.watched(), 1);
    since.forget([cr, key]);
    assert_eq!(since.watched(), 0);
}
