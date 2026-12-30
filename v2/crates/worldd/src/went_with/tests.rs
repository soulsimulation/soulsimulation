//! What goes with a building of the test world that an edit takes away: how many, whose, and nothing of what is hidden.

use super::*;
use replica::apply::Replica;
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Rest};
use replica::encode::{Name, Value};
use replica::ids::Scope;
use replica::intents::DETAIL_MOST;
use replica::who_may::F_OWNER;
use replica::world_model::Audience;

struct W {
    live: Replica,
    rules: Rules,
    building: Id,
    /// The boxes in its rooms, in order.
    boxes: Vec<Id>,
}

/// The test world with `things` boxes in its rooms, its hall and on its square.
fn world(things: usize) -> W {
    let text = testworld::generate(1, things).unwrap().text;
    let im = import_eden::load(&text).expect("it loads");
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let live = Replica::restored(header, im.tree.frozen(), next);
    let building = im.nodes["building"];
    let boxes = under(live.tree(), building, |kind| kind == "box");
    W {
        live,
        rules: im.rules,
        building,
        boxes,
    }
}

/// Every node in `id` whose plain kind `is` one asked for, in order.
fn under(tree: &Tree, id: Id, is: impl Fn(&str) -> bool) -> Vec<Id> {
    let (mut out, mut stack) = (Vec::new(), vec![tree.handle(id).unwrap()]);
    while let Some(h) = stack.pop() {
        stack.extend(tree.children(h).unwrap());
        let n = tree.node(h).unwrap();
        let kind = plain(n.kind().as_str());
        if n.id() != id && is(kind.rsplit(':').next().unwrap_or(kind)) {
            out.push(n.id());
        }
    }
    out.sort();
    out
}

fn removes(id: Id) -> Op {
    Op::Remove {
        node: Ref::Node(id),
    }
}

impl W {
    fn owned(&mut self, node: Id, owner: Value) {
        let change = Change::Set {
            node,
            field: F_OWNER,
            to: owner,
            by: None,
        };
        let effect = Effect {
            envelope: Envelope {
                sequence: self.live.version(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let part = crate::undo::part_on(&self.live, vec![effect]).expect("a part");
        self.live.apply(&part).expect("its owner");
    }

    fn goes(&self, ops: &[Op], hidden: &[Id]) -> Option<Went> {
        of(self.live.tree(), &self.rules, ops, &|id| {
            hidden.contains(&id)
        })
    }
}

fn soul(n: u64) -> Id {
    Id::new(Scope([0x50; 16]), n).unwrap()
}

/// The things in it are counted, by kind and number, and its floors, rooms and windows are not; what the edit names
/// itself went by itself.
#[test]
fn i11587_what_was_in_a_house_is_counted_and_its_rooms_are_not() {
    let w = world(60);
    assert!(w.boxes.len() > 1, "{} boxes in it", w.boxes.len());
    let not = |k: &str| ["floor", "room", "window", "place"].contains(&k);
    let things = under(w.live.tree(), w.building, |k| !not(k)).len();
    assert!(things > w.boxes.len(), "its doors too");
    let went = w.goes(&[removes(w.building)], &[]).expect("things go");
    let said = and(None, Some(went), false).expect("it is said");
    let fact = said.went.expect("as a fact");
    assert_eq!(
        (fact.things, &fact.souls[..], fact.souls_in_all),
        (things as u64, &[][..], 0)
    );
    assert_eq!(said.left, [Name::new(WENT_WITH).unwrap()]);
    let begins = format!("with it went {things} things that were in or on it: ");
    assert!(said.words.starts_with(&begins), "{}", said.words);
    let boxes = format!("box ({})", w.boxes.len());
    assert!(said.words.contains(&boxes), "{}", said.words);
    let ends = "; next: an undo brings all of it back";
    assert!(said.words.ends_with(ends), "{}", said.words);
    let two = [removes(w.building), removes(w.boxes[0])];
    let went = w.goes(&two, &[]).expect("the others go");
    let said = and(None, Some(went), true).expect("it is said");
    assert_eq!(said.went.map(|w| w.things), Some(things as u64 - 1));
    assert!(
        said.words.starts_with("with them would go "),
        "{}",
        said.words
    );
}

/// Somebody's own comes first, by name with whose it is; a group's is in the words alone, the world's is anybody's, and
/// what not everyone may see is counted and no more.
#[test]
fn i11587_whose_they_were_is_said_and_nothing_of_what_is_hidden() {
    let mut w = world(60);
    let [guitar, drum, stone, secret, room] = [0, 1, 2, 3, 4].map(|n| w.boxes[n]);
    let name = |t: &str| Value::Text(Name::new(t).unwrap());
    w.owned(guitar, soul(3).to_value());
    w.owned(drum, name("group:band"));
    w.owned(stone, name("owner:god"));
    w.owned(secret, soul(4).to_value());
    let went = w.goes(&[removes(w.building)], &[secret, room]).unwrap();
    let said = and(None, Some(went), false).unwrap();
    let (words, fact) = (said.words, said.went.unwrap());
    assert_eq!(
        (fact.souls, fact.souls_in_all),
        (vec![(guitar, soul(3))], 1)
    );
    for says in [
        ", 2 of them somebody's own: ".to_owned(),
        format!("the box {} (Soul {}'s)", show(guitar), show(soul(3))),
        format!("the box {} (the band group's)", show(drum)),
        "; 2 of them not everyone may see".to_owned(),
    ] {
        assert!(words.contains(&says), "{says}: {words}");
    }
    for hidden in [secret, soul(4), stone] {
        assert!(!words.contains(&show(hidden)), "{words}");
    }
}

/// Of many the fact names at most 32 and says how many there are; the words stay within an answer's length, the next step
/// whole, also behind others.
#[test]
fn i11587_of_many_the_first_are_named_and_the_rest_is_counted() {
    let mut w = world(800);
    let own: Vec<Id> = w.boxes.iter().take(40).copied().collect();
    let many = own.len();
    assert!(many > STAYED_MOST, "{many} boxes in it");
    for id in own {
        w.owned(id, soul(1).to_value());
    }
    let went = w.goes(&[removes(w.building)], &[]);
    let before = said::and(None, Some(("souls:shuts-off", "x".repeat(200))));
    let said = and(before, went, false).unwrap();
    let fact = said.went.unwrap();
    assert_eq!(
        (fact.souls.len(), fact.souls_in_all),
        (STAYED_MOST, many as u64)
    );
    assert_eq!(said.left.len(), 2);
    assert!(said.words.len() <= DETAIL_MOST, "{}", said.words);
    assert!(
        said.words
            .ends_with("; next: an undo brings all of it back")
    );
}

/// All that is in a Soul's chest is the Soul's, the chest first. A thing with nothing in it takes nothing along.
#[test]
fn i11587_a_thing_with_nothing_in_it_takes_nothing_along() {
    let mut w = world(60);
    assert_eq!(w.goes(&[removes(w.boxes[0])], &[]), None);
    assert!(and(None, None, false).is_none());
    w.owned(w.building, soul(7).to_value());
    let last = *w.boxes.last().unwrap();
    w.owned(last, soul(8).to_value());
    let went = w.goes(&[removes(w.building)], &[]).unwrap();
    assert_eq!(went.own.len(), went.things, "all of it is somebody's");
    assert_eq!(
        went.fact().souls[0],
        (last, soul(8)),
        "the marked one first"
    );
    assert_eq!(went.fact().souls[1].1, soul(7));
}
