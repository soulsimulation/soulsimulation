//! What a container's take yields beyond its kind (#4837): a stock's `carries` (entry section 15, SA-F12), the text
//! fields of the yielded thing that come by reference from a library the world supplies (a book's title and first
//! page). The world works out each stocked container's pile once, from its own data ([`Stocked`]); a `create` of the
//! stock's kind at that container then gives the made thing the fields of the row at the top of the pile. No code
//! here names a kind, a field or a library.
//!
//! - **The pile.** A copy of a stock row (`content/worlds/<world>/stock.json`) holds `start` rows of its draw's pool,
//!   from `offset` on: row `j` of the pile is `pool[(offset + j) mod pool size]`. A take yields the row at index
//!   `(count - 1) mod start`, the top of the pile, `count` being the container's count field as the take reads it
//!   (before it falls), or `start` while that field was never written.
//! - **Deterministic.** The pile and the pool are the world's own data, fixed at its start; the count is the tree's.
//!   Nothing here reads a clock or draws a number.
//!
//! - **The count falls with each take** (#6369): the take's form is bound as the make and then its stock's count by
//!   -1 (`skills::form_runner`, from the entry's own `stock` section), so the next take reads the row below. A copy
//!   seeded with a stock file starts with its row's `count` written (`worldd::stock`); one seeded before has it
//!   unwritten and falls from the entry's default, which may be above the pile: the row is `(count - 1) mod start`,
//!   so two takes in a row never give the same row. A take from an empty stock is refused by its form's need.
//! - **Never two of one while another is there** (#11584): a take passes over a row whose thing is still out in the
//!   world (of the yielded kind, holding all of the row's references, made this tick or before) and gives the highest
//!   row that is not. So what a Soul puts back on its own pile is what the next one takes there, in whichever order two
//!   of them return. A book put on another container's pile counts there and stays a row of the pile it came from.
//!   Every row out: the row its count names, as above. Nothing is written for it; it is read off the world at the take.
//! - **Said by the kind** (#11584): a container no stock row names has the pile its entry's own `draw` gives
//!   ([`Stocks::by_entry`]): one of a world made before the row was, and one a creator puts down later.
//! - **Filling again is a form**, not a key here: a take arms a world form by `timer`, and that form sets the count
//!   (the market stall's `restock`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use replica::effects::{Body, Change};
use replica::encode::Value;
use replica::ids::Id;
use replica::world_model::plain;

use super::amounts::View;

/// One stocked container's pile: the kind it yields, its count field, its pile's start and size, and the pool its
/// rows come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Stocked {
    /// The yielded kind's plain name (`namespace:name`).
    pub kind: String,
    /// The container's count field, by number.
    pub count: u64,
    /// How many rows the copy's pile holds when the world starts (its stock row's `count`), at least 1.
    pub start: i64,
    /// Where the copy's pile starts in the pool.
    pub offset: u64,
    /// The pool, in its library's order: each row's carried fields, the yielded kind's field number to its value.
    pub pool: Arc<Vec<BTreeMap<u64, Value>>>,
}

/// The world's stocked containers: by node, those its stock file's rows name; by entry, the pile of any other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stocks {
    by_node: BTreeMap<Id, Stocked>,
    /// By the entry's name, the pile its own `draw` gives a container no row names. Its `offset` is not read: each
    /// container's is worked out from its own id ([`Stocks::pile`]).
    pub by_entry: BTreeMap<String, Stocked>,
}

/// Ids next to each other, multiplied by this (2^64 over the golden ratio, odd), have high bits far apart: their piles
/// begin all over a pool of any size.
const APART: u64 = 0x9e37_79b9_7f4a_7c15;

impl Stocks {
    pub fn new() -> Stocks {
        Stocks::default()
    }

    /// The pile of `node`, whose entry is `entry`: its stock row's (one that carries nothing too), else its entry's. Of
    /// an entry's, each container starts where its own id says, so two put down one after the other do not begin with
    /// the same row, and a restart gives the same.
    pub fn pile(&self, node: Id, entry: &str) -> Option<Cow<'_, Stocked>> {
        if let Some(s) = self.by_node.get(&node) {
            return Some(Cow::Borrowed(s));
        }
        let s = self.by_entry.get(entry)?;
        let size = (s.pool.len() as u64).max(1);
        Some(Cow::Owned(Stocked {
            offset: (node.counter().wrapping_mul(APART) >> 32) % size,
            ..s.clone()
        }))
    }
}

impl Deref for Stocks {
    type Target = BTreeMap<Id, Stocked>;
    fn deref(&self) -> &Self::Target {
        &self.by_node
    }
}

impl DerefMut for Stocks {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.by_node
    }
}

impl<const N: usize> From<[(Id, Stocked); N]> for Stocks {
    fn from(rows: [(Id, Stocked); N]) -> Stocks {
        Stocks {
            by_node: BTreeMap::from(rows),
            by_entry: BTreeMap::new(),
        }
    }
}

impl Stocked {
    /// The fields a take gives the thing it yields while the container's count is `count` (`None`: never written):
    /// the row at the top of the pile. None when the pool is empty.
    pub fn carried(&self, count: Option<i64>) -> BTreeMap<u64, Value> {
        let size = self.pool.len() as u64;
        if size == 0 {
            return BTreeMap::new();
        }
        let start = self.start.max(1);
        // A count above the pile (a copy seeded before its count was written reads its entry's default) walks round
        // the pile: two takes in a row never give the same row (#6369).
        let top = (count.unwrap_or(start).max(1) - 1) % start;
        self.pool[self.row(top)].clone()
    }

    /// The pool's place of row `j` of the pile, the pool holding at least one.
    fn row(&self, j: i64) -> usize {
        (self.offset.wrapping_add(j as u64) % self.pool.len() as u64) as usize
    }

    /// The fields a take gives in the world as `view` has it (what this tick made and removed included): the highest
    /// row of the pile whose thing is not out, else, with all of them out, [`Stocked::carried`]'s.
    pub(crate) fn taken(&self, count: Option<i64>, view: &View<'_>) -> BTreeMap<u64, Value> {
        // A stock that carries nothing (food, wood) asks nothing of the world.
        if self.pool.iter().all(BTreeMap::is_empty) {
            return self.carried(count);
        }
        let out = self.out(view);
        (0..self.start.max(1).min(self.pool.len() as i64))
            .rev()
            .map(|j| self.row(j))
            .find(|at| !out.contains(at))
            .map_or_else(|| self.carried(count), |at| self.pool[at].clone())
    }

    /// The pool's rows whose thing is out: one pass over the world for all of them.
    fn out(&self, view: &View<'_>) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        let mut see = |node: Id, kind: &str, fields: &BTreeMap<u64, Value>| {
            if plain(kind) != self.kind {
                return;
            }
            let held = |row: &BTreeMap<u64, Value>| {
                !row.is_empty() && row.iter().all(|(n, v)| fields.get(n) == Some(v))
            };
            let mut rows = (0..)
                .zip(self.pool.iter())
                .filter(|(_, r)| held(r))
                .peekable();
            if rows.peek().is_some() && !view.removed(node) {
                out.extend(rows.map(|(at, _)| at));
            }
        };
        let mut next = vec![view.tree.root()];
        while let Some(h) = next.pop() {
            if let Some(n) = view.tree.node(h) {
                see(n.id(), n.kind().as_str(), n.fields());
            }
            next.extend(view.tree.children(h).unwrap_or(&[]));
        }
        for e in view.out {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                if let Change::Create {
                    node, kind, fields, ..
                } = &c.change
                {
                    see(*node, kind.as_str(), fields);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use replica::effects::Effect;

    use super::*;

    fn pool(n: u64) -> Arc<Vec<BTreeMap<u64, Value>>> {
        Arc::new(
            (0..n)
                .map(|r| BTreeMap::from([(29, Value::Uint(r))]))
                .collect(),
        )
    }

    /// The top of the pile is the row at `count - 1` from the copy's offset, wrapping round the pool; a count never
    /// written is the pile's start; a count past the pile's start walks round the pile (#6369).
    #[test]
    fn the_top_of_the_pile_is_the_row_at_count_less_one() {
        let s = Stocked {
            kind: "eden:book".into(),
            count: 28,
            start: 4,
            offset: 8,
            pool: pool(10),
        };
        assert_eq!(s.carried(None), BTreeMap::from([(29, Value::Uint(1))]));
        assert_eq!(s.carried(Some(1)), BTreeMap::from([(29, Value::Uint(8))]));
        assert_eq!(s.carried(Some(2)), BTreeMap::from([(29, Value::Uint(9))]));
        assert_eq!(s.carried(Some(100)), s.carried(None));
        assert_eq!(s.carried(Some(0)), s.carried(Some(1)));
        let empty = Stocked {
            pool: Arc::new(Vec::new()),
            ..s
        };
        assert!(empty.carried(None).is_empty());
    }

    /// #6369: a copy seeded before its count was written falls from its entry's default (100 on a pile of 24): each
    /// take in a row gives another row, and a count never written still gives the pile's top.
    #[test]
    fn a_count_above_the_pile_gives_another_row_at_each_take() {
        let s = Stocked {
            kind: "eden:book".into(),
            count: 28,
            start: 24,
            offset: 0,
            pool: pool(100),
        };
        let rows: Vec<_> = [100, 99, 98].map(|n| s.carried(Some(n))).into();
        assert_ne!(rows[0], rows[1]);
        assert_ne!(rows[1], rows[2]);
        assert_ne!(rows[0], rows[2]);
        assert_eq!(s.carried(None), BTreeMap::from([(29, Value::Uint(23))]));
        assert_eq!(s.carried(Some(24)), s.carried(None));
    }

    fn id(n: u64) -> Id {
        Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap()
    }

    /// A world whose ground holds things of kind `kind`: node `n` with the reference `r` of [`pool`]'s rows and a field
    /// of its own, for each `(n, r)`.
    fn world(kind: &str, things: &[(u64, u64)]) -> replica::tree::Tree {
        use replica::world_model::{parse_kinds, parse_world};
        let kinds = format!(
            "{{1: \"t:ground\", 2: \"place\", 11: [\"thing\"]}}\n{{1: \"{kind}\", 2: \"thing\"}}"
        );
        let nodes: String = things
            .iter()
            .map(|(n, r)| format!(", {{1: {n}, 2: \"{kind}\", 3: 1, 6: {{29: {r}, 31: 7}}}}"))
            .collect();
        let world = format!("{{1: [], 2: {{}}, 3: [{{1: 1, 2: \"t:ground\"}}{nodes}], 4: []}}");
        let kinds = parse_kinds(&kinds).expect("kinds");
        replica::tree::Tree::load(&parse_world(&kinds, &world).expect("a world"))
            .expect("loads")
            .0
    }

    fn pile() -> Stocked {
        Stocked {
            kind: "t:book".into(),
            count: 28,
            start: 4,
            offset: 8,
            pool: pool(10),
        }
    }

    /// The row a take gives with `tree` and this tick's `out`.
    fn row(s: &Stocked, count: Option<i64>, tree: &replica::tree::Tree, out: &[Effect]) -> u64 {
        match s.taken(count, &View { tree, out }).get(&29) {
            Some(Value::Uint(r)) => *r,
            other => panic!("a row: {other:?}"),
        }
    }

    /// #11584: a pile of rows 8, 9, 0, 1 (its top). A take passes over what is out, whatever the count says, so two that
    /// return in the wrong order get no second copy: rows 1 and 0 taken, 1 put back first, the next take is 1 again
    /// (the count alone names 0, which is still out). With all four out the count's row, as before.
    #[test]
    fn a_take_never_gives_a_row_whose_thing_is_still_out() {
        let s = pile();
        assert_eq!(row(&s, Some(4), &world("t:book", &[]), &[]), 1);
        assert_eq!(row(&s, Some(3), &world("t:book", &[(100, 1)]), &[]), 0);
        assert_eq!(row(&s, Some(3), &world("t:book", &[(101, 0)]), &[]), 1);
        assert_eq!(s.carried(Some(3))[&29], Value::Uint(0), "the count's row");
        // One reader alone gets the row his count names, down the pile and back.
        assert_eq!(
            row(&s, Some(2), &world("t:book", &[(100, 1), (101, 0)]), &[]),
            9
        );
        let all = [(100, 1), (101, 0), (102, 9), (103, 8)];
        assert_eq!(row(&s, Some(4), &world("t:book", &all), &[]), 1);
        assert_eq!(row(&s, Some(2), &world("t:book", &all), &[]), 9);
        // Another kind that carries the same row is no copy of it.
        assert_eq!(row(&s, Some(4), &world("t:mug", &[(100, 1)]), &[]), 1);
    }

    /// #11584: two takers in one tick: what the first made this tick is out for the second, though no log holds it yet;
    /// and a book put back in the same tick is not.
    #[test]
    fn what_this_tick_made_and_removed_counts() {
        use replica::effects::{Actor, Cause, ChangeRec, Envelope, Rest};
        use replica::pose::{Frame, Pose, Quat, Support, Vec3};
        let entry = |change: Change| Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node: id(1),
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        // Under its pinned name, as the world makes one: that is the same kind.
        let pinned = format!("t:book@1220{}", "ab".repeat(32));
        let made = entry(Change::Create {
            node: id(200),
            kind: replica::encode::Name::new(&pinned).unwrap(),
            pose: Pose {
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                frame: Frame {
                    node: id(1),
                    slot: None,
                },
                support: Support::Surface {
                    surface: id(1),
                    height: 0,
                },
            },
            audience: replica::world_model::Audience::Everyone,
            fields: BTreeMap::from([(29, Value::Uint(1))]),
        });
        let s = pile();
        let none = world("t:book", &[]);
        assert_eq!(row(&s, None, &none, std::slice::from_ref(&made)), 0);
        let gone = entry(Change::Remove { node: id(200) });
        assert_eq!(row(&s, None, &none, &[made, gone]), 1);
        let back = entry(Change::Remove { node: id(100) });
        let one = world("t:book", &[(100, 1)]);
        assert_eq!(row(&s, None, &one, std::slice::from_ref(&back)), 1);
    }

    /// #11584: two containers whose piles share rows: the row that one's thing has is not given by the other.
    #[test]
    fn a_second_container_does_not_give_what_is_out_from_the_first() {
        let (a, b) = (
            pile(),
            Stocked {
                offset: 7,
                ..pile()
            },
        );
        let none = world("t:book", &[]);
        assert_eq!(row(&a, None, &none, &[]), 1);
        assert_eq!(row(&b, None, &none, &[]), 0, "rows 7, 8, 9, 0");
        let out = world("t:book", &[(100, 0)]);
        assert_eq!(row(&b, None, &out, &[]), 9, "taken from the first pile");
        assert_eq!(row(&a, None, &out, &[]), 1);
    }

    /// #11584: a stock that carries nothing gives nothing, and rows of the library with none of the carried texts (empty
    /// ones) are never taken for one that is out.
    #[test]
    fn an_empty_row_is_never_out() {
        let tree = world("t:book", &[(100, 1)]);
        let view = View {
            tree: &tree,
            out: &[],
        };
        let empty = |n: usize| Stocked {
            pool: Arc::new(vec![BTreeMap::new(); n]),
            ..pile()
        };
        assert!(empty(0).taken(None, &view).is_empty());
        assert!(empty(10).taken(None, &view).is_empty());
        let mut some = vec![BTreeMap::new(); 10];
        some[0] = BTreeMap::from([(29, Value::Uint(1))]);
        let s = Stocked {
            pool: Arc::new(some),
            ..pile()
        };
        assert!(s.taken(None, &view).is_empty(), "row 1, which has no text");
    }

    /// #11584: a container no row names has its entry's pile, from where its own id says: the same each time, another
    /// row for the next one put down. One with a row keeps it, also a row that carries nothing.
    #[test]
    fn a_container_no_row_names_has_its_entrys_pile() {
        let mut s = Stocks::from([(
            id(100),
            Stocked {
                pool: Arc::new(Vec::new()),
                ..pile()
            },
        )]);
        s.by_entry.insert(
            "t:shelf".into(),
            Stocked {
                offset: 0,
                ..pile()
            },
        );
        let top = |n: u64| s.pile(id(n), "t:shelf").unwrap().carried(None);
        assert!(top(100).is_empty(), "its row says it carries nothing");
        assert_eq!(top(101), top(101));
        // The piles of a hundred ids in a row begin all over the pool, whatever its size.
        for size in [61u64, 100, 122, 200] {
            s.by_entry.get_mut("t:shelf").unwrap().pool = pool(size);
            let begins: BTreeSet<u64> = (101..=200)
                .map(|n| s.pile(id(n), "t:shelf").unwrap().offset)
                .collect();
            assert!(begins.len() > 40, "{size}: {begins:?}");
        }
        s.by_entry.get_mut("t:shelf").unwrap().pool = pool(10);
        assert!(s.pile(id(101), "t:box").is_none());
        let most = Id::new(replica::ids::FIXTURE_SCOPE_A, (1 << 53) - 1).unwrap();
        assert!(s.pile(most, "t:shelf").is_some(), "no count overflows");
    }
}
