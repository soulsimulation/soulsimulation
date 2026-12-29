//! A stock that refills never stays empty: its refill begins without an act where no act could begin it.
//!
//! A stock is a whole number of a thing's that an act of the thing takes from, and in the same act sets the timer of a
//! form of the world's that fills it again (a stall's apples, a toilet's water, the ladles beside a pot). That timer was
//! the only way a refill began. A stock that came to be low in another way (an edit, an undo, a world begun so) had none,
//! and where nothing was left no act could take from it and set one: it stayed empty for good, whatever its words said.
//!
//! So, where nothing is left, or no more than the refill's own needs say, the world sets that timer itself. A stock that
//! only holds fewer than its refill makes it, with no need that says when it is low, stays as its creator set it until
//! somebody takes from it.
//!
//! After each tick's commits every thing whose fields they wrote is looked at ([`Refills::due`]), and each thing of the
//! world at a start's first tick: where a refill could be done now and none is pending, its timer is set, as the act
//! that takes would. It is read from the entries alone ([`of`]), so it is one rule for every kind, a creator's too.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Actor, Body, Cause, Change, Effect, Envelope, Rest, TimerRec, TransferRec};
use replica::encode::Name;
use replica::ids::{Id, Minter};
use replica::rules::json::Value as Json;
use replica::sky::as_int;
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};

/// The soonest a refill the world itself starts is due, µs: one that is refused as it falls due is tried again, never
/// every tick.
const SOONEST: Micros = 1_000_000;

/// A whole-number field of a kind's: its number, what it is when nothing was written, and its bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Count {
    n: u64,
    default: i64,
    min: i64,
    max: Option<i64>,
}

/// What a refill makes of a count: this number, or this many more.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fill {
    To(i64),
    By(i64),
}

/// One form of a kind's that fills a stock again.
#[derive(Clone, Debug, PartialEq)]
struct Refill {
    /// Its timer's name: the form's, in the entry's own namespace.
    timer: Name,
    /// How long after an act took from the stock it comes, µs: the least its acts say.
    after: Micros,
    /// The counts its needs read, each with the most it may be.
    needs: Vec<(Count, i64)>,
    fills: Vec<(Count, Fill)>,
}

impl Refill {
    /// Whether it would be done on a thing whose fields hold `has`, and fill something: where its needs say at how many,
    /// and with no need, a count that is at its least.
    fn low(&self, has: &dyn Fn(&Count) -> i64) -> bool {
        let filled = |(c, fill): &(Count, Fill)| match fill {
            Fill::To(to) => Some(*to),
            Fill::By(by) => has(c).checked_add(*by),
        };
        self.needs.iter().all(|(c, most)| has(c) <= *most)
            && (self.fills.iter())
                .all(|f| filled(f).is_some_and(|v| v >= f.0.min && f.0.max.is_none_or(|m| v <= m)))
            && (self.fills.iter()).any(|f| {
                filled(f).is_some_and(|v| v > has(&f.0))
                    && (!self.needs.is_empty() || has(&f.0) <= f.0.min)
            })
    }
}

fn whole(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok(),
        _ => None,
    }
}

fn text<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Json::str)
}

fn list<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    v.get(key).and_then(Json::arr).unwrap_or(&[])
}

/// The refills of a kind, from its `entry`: each form of the world's that a timer starts, with no steps, that needs
/// nothing but counts at most so many, does nothing but fill counts and set timers, and whose timer an act that takes
/// from one of those counts sets.
fn of(entry: &Json) -> Vec<Refill> {
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let ns = text(entry, "kind")
        .and_then(|k| k.split_once(':'))
        .map_or("souls", |(ns, _)| ns);
    let count = |name: &str| {
        let def = entry.get("state").and_then(|s| s.get(name))?;
        (text(def, "type") == Some("int")).then_some(())?;
        Some(Count {
            n: u64::try_from(whole(def.get("n"))?).ok()?,
            default: whole(def.get("default")).unwrap_or(0),
            min: whole(def.get("min")).unwrap_or(0),
            max: whole(def.get("max")),
        })
    };
    let one = |name: &str, form: &Json| {
        let timed = text(form, "who") == Some("world") && text(form, "starts") == Some("timer");
        (timed && list(form, "steps").is_empty()).then_some(())?;
        let mut needs = Vec::new();
        for need in list(form, "needs") {
            // (a need that says anything more is no plain "at most")
            let plain = need
                .obj()?
                .iter()
                .all(|(k, _)| matches!(k.as_str(), "need" | "field" | "at_most" | "says"));
            (plain && text(need, "need") == Some("state")).then_some(())?;
            needs.push((count(text(need, "field")?)?, whole(need.get("at_most"))?));
        }
        let (mut fills, mut names) = (Vec::new(), Vec::new());
        for effect in list(form, "effects") {
            match text(effect, "change")? {
                "timer" => {}
                "set" => {
                    let field = text(effect, "field")?;
                    let fill = match (whole(effect.get("to")), whole(effect.get("by"))) {
                        (Some(to), None) => Fill::To(to),
                        (None, Some(by)) if by > 0 => Fill::By(by),
                        _ => return None,
                    };
                    fills.push((count(field)?, fill));
                    names.push((field, fill));
                }
                _ => return None,
            }
        }
        let takes = |(act, form): &(String, Json)| {
            let lowers = |(field, fill): &(&str, Fill)| {
                list(form, "effects")
                    .iter()
                    .any(|e| match text(e, "change") {
                        Some("set") if text(e, "field") == Some(*field) => {
                            whole(e.get("by")).is_some_and(|by| by < 0)
                                || whole(e.get("to")).is_some_and(|to| match fill {
                                    Fill::To(full) => to < *full,
                                    Fill::By(_) => to == 0,
                                })
                        }
                        Some("transfer") => {
                            text(e, "field") == Some(*field) && text(e, "from") == Some("this")
                        }
                        // (a pile's `take` makes one of its kind, and its count goes down by one with it)
                        Some("create") => (entry.get("stock").and_then(Json::obj).unwrap_or(&[]))
                            .iter()
                            .any(|(_, pile)| {
                                text(pile, "count") == Some(*field)
                                    && text(pile, "take") == Some(act.as_str())
                            }),
                        _ => false,
                    })
            };
            let after = list(form, "effects")
                .iter()
                .filter(|e| text(e, "change") == Some("timer") && text(e, "form") == Some(name))
                .filter_map(|e| whole(e.get("after_us")))
                .min()?;
            names.iter().any(lowers).then_some(after)
        };
        let after = forms.iter().filter_map(takes).min()?;
        Some(Refill {
            timer: Name::new(&format!("{ns}:{name}"))?,
            after: after.max(SOONEST),
            needs,
            fills,
        })
    };
    forms.iter().filter_map(|(n, f)| one(n, f)).collect()
}

/// The things `effects` wrote a field of or brought into the world, and those of which they cleared a timer.
fn touched(effects: &[Effect]) -> (BTreeSet<Id>, BTreeSet<Id>) {
    let (mut wrote, mut cleared) = (BTreeSet::new(), BTreeSet::new());
    for e in effects {
        let changes = match &e.body {
            Body::Changes(changes) => changes,
            Body::Transfer(TransferRec::Arrive { carried, .. }) => carried,
            Body::Timers(timers) => {
                if timers.iter().any(|t| matches!(t, TimerRec::Clear { .. })) {
                    cleared.insert(e.envelope.node);
                }
                continue;
            }
            _ => continue,
        };
        for c in changes {
            if let Change::Create { node, .. } | Change::Set { node, .. } = &c.change {
                wrote.insert(*node);
            }
        }
    }
    (wrote, cleared)
}

/// Every thing of `tree`.
pub(crate) fn all(tree: &Tree) -> BTreeSet<Id> {
    let (mut out, mut open) = (BTreeSet::new(), vec![tree.root()]);
    while let Some(h) = open.pop() {
        out.extend(tree.node(h).map(|n| n.id()));
        open.extend(tree.children(h).unwrap_or(&[]));
    }
    out
}

/// The world's refills, read once a kind.
#[derive(Default)]
pub struct Refills {
    begun: bool,
    /// Things of which a timer was cleared in the last tick: looked at once what it started is written.
    again: BTreeSet<Id>,
    /// Each kind's, by the entry a thing is read by and its own kind.
    kinds: BTreeMap<String, Vec<Refill>>,
}

impl Refills {
    /// After a tick's commits, `effects`, at `now`: the timer entry of each refill that could be done and is not on its
    /// way, on its thing. `entry`: a thing's entry.
    pub fn due<'a>(
        &mut self,
        tree: &Tree,
        effects: &[Effect],
        entry: &dyn Fn(&NodeRef<'_>) -> Option<Cow<'a, Json>>,
        mint: &mut Minter,
        now: Micros,
    ) -> Vec<Effect> {
        let (mut nodes, cleared) = touched(effects);
        match std::mem::replace(&mut self.begun, true) {
            true => nodes.extend(&self.again),
            false => nodes = all(tree),
        }
        nodes.retain(|n| !cleared.contains(n));
        self.again = cleared;
        let mut out = Vec::new();
        for node in nodes {
            let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
                continue;
            };
            let kind = n.kind().as_str();
            let name = format!("{} {kind}", import_eden::entry_name(kind, n.fields()));
            let read = || entry(&n).map_or_else(Vec::new, |e| of(&e));
            let refills = self.kinds.entry(name).or_insert_with(read);
            let has = |c: &Count| n.fields().get(&c.n).and_then(as_int).unwrap_or(c.default);
            for refill in refills.iter().filter(|r| r.low(&has)) {
                if tree.timers_on(node).any(|(_, t)| t.name == refill.timer) {
                    continue;
                }
                let Ok(timer) = mint.mint() else { continue };
                out.push(Effect {
                    envelope: Envelope {
                        sequence: 0,
                        at: now,
                        cause: Cause::World,
                        actor: Actor::World,
                        audience: n.audience(),
                        node,
                    },
                    body: Body::Timers(vec![TimerRec::Set {
                        timer,
                        due: now.saturating_add(refill.after),
                        name: refill.timer.clone(),
                    }]),
                    events: None,
                    rest: Rest::new(),
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::rules::json::parse;
    use std::path::Path;

    fn kinds(dir: &Path, out: &mut Vec<Json>) {
        for f in std::fs::read_dir(dir).expect("the library").flatten() {
            match f.path() {
                p if p.is_dir() => kinds(&p, out),
                p if p.extension().is_some_and(|e| e == "json") => {
                    out.extend(parse(&std::fs::read_to_string(p).expect("a kind")).ok());
                }
                _ => {}
            }
        }
    }

    /// The library's stocks that refill are found, meals and others; a fire that burns down, a plant that grows and a
    /// lamp that goes out are none.
    #[test]
    fn i10483_the_librarys_refills_are_read_from_their_entries() {
        let mut all = Vec::new();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        kinds(&dir, &mut all);
        let found: BTreeMap<String, Vec<Refill>> = (all.iter())
            .filter_map(|e| Some((text(e, "kind")?.to_owned(), of(e))))
            .filter(|(_, refills)| !refills.is_empty())
            .collect();
        println!("#10483 {:?}", found.keys().collect::<Vec<_>>());
        for (kind, after, most) in [
            ("eden:shared_meal", 120_000_000, Some(1)),
            ("eden:toilet", 30_000_000, Some(0)),
            ("eden:notice_board", 3_600_000_000, None),
            ("eden:wildflowers", 600_000_000, None),
            ("eden:firewood", 600_000_000, None),
        ] {
            let refill = &found.get(kind).unwrap_or_else(|| panic!("{kind}"))[0];
            assert_eq!(refill.after, after, "{kind}");
            let says = refill.needs.first().map(|(_, most)| *most);
            assert_eq!(says, most, "{kind}");
        }
        assert_eq!(found["eden:shared_meal"].len(), 2, "ladles and spoons");
        for none in ["eden:campfire", "eden:planter", "eden:bell"] {
            assert!(!found.contains_key(none), "{none}");
        }
    }

    /// A refill is due while its needs hold and it would add something within the count's bounds.
    #[test]
    fn i10483_a_refill_is_due_only_when_it_can_be_done_and_adds() {
        let left = Count {
            n: 28,
            default: 6,
            min: 0,
            max: Some(6),
        };
        let refill = |needs: &[i64], fill| Refill {
            timer: Name::new("test:refill").expect("a name"),
            after: SOONEST,
            needs: needs.iter().map(|most| (left, *most)).collect(),
            fills: vec![(left, fill)],
        };
        for (needs, fill, has, due) in [
            (&[1][..], Fill::By(4), 0, true),
            (&[1], Fill::By(4), 1, true),
            (&[1], Fill::By(4), 2, false),
            (&[], Fill::By(4), 0, true),
            (&[], Fill::By(4), 1, false),
            (&[], Fill::To(6), 0, true),
            (&[], Fill::To(6), 1, false),
            (&[], Fill::To(6), 5, false),
            (&[5], Fill::To(6), 5, true),
            (&[], Fill::To(6), 6, false),
            (&[0], Fill::To(6), 5, false),
        ] {
            let low = refill(needs, fill).low(&|_| has);
            assert_eq!(low, due, "{needs:?} {fill:?} at {has}");
        }
    }
}
