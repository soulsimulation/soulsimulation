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
    assert!(refused.detail.contains("next:"), "{refused:?}");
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
                assert_eq!(facts(&r), [(cr, Fact::Field(k))]);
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
    assert_eq!(facts(&undo(&mut w)), [(cr, Fact::Field(F_OWNER))]);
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
        w.history.since.forget(b.ids());
    }
    assert_eq!(watched(&w), 0);
    let mut since = Since::default();
    since.watch([cr, cr]);
    since.forget([cr]);
    assert_eq!(since.watched(), 1);
    since.forget([cr, key]);
    assert_eq!(since.watched(), 0);
}
