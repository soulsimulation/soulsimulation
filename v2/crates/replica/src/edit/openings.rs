//! What holds an opening of a standing wall together (#11801): its link, that link's row at the owner, and the door that
//! hangs in it. A fence, a kerb, a room's wall alike: nothing here asks what the owner is. The world's check
//! ([`super::check`]) and a client's own on its copy (`wasm`) ask the same functions, so they answer the same.
//!
//! - **Taken away** ([`super::Op::LinkOut`]): the link goes together with its row, never one without the other.
//! - **Moved, turned or made wider**: its row is written anew ([`super::Op::Rows`], [`super::Op::Set`]) and its link
//!   stays. A batch that leaves a link without its row, or a row whose link is not there, is refused ([`ROW`]): the
//!   ground could not be read by it.
//! - **A door that hangs in it** goes with it or the wish is refused ([`DOOR`]): a door that is taken away takes its
//!   opening along as it always did, and a moved one is moved in the same batch. An opening made wider or narrower
//!   takes a door that the same batch makes as much larger or smaller ([`crate::tree::F_SCALE`]): a house made larger
//!   whole.

use crate::encode::Value;
use crate::ids::Id;
use crate::world_model::show;
use std::collections::BTreeSet;

/// A link to be taken away that is not there, or not any more.
pub const MISSING: &str = "edit.link-missing";
/// An opening that a door hangs in is taken away or moved without it.
pub const DOOR: &str = "edit.door-in-it";
/// An opening's link and its row do not go together.
pub const ROW: &str = "edit.doorway-row";
/// The type of an opening's link, and its owner's field of rows (`sim::ground::scene`).
pub const DOORWAY: &str = "eden:doorway";
pub const F_DOORWAYS: u64 = 22;
/// A door's field naming the link it hangs in.
pub const F_HANGS: u64 = 7;

type Why = (&'static str, String);

/// A door in an opening, as a batch leaves it.
pub struct Hung {
    /// Its id, as a refusal names it.
    pub door: String,
    /// Whether it is the opening's owner itself: a gate.
    pub itself: bool,
    /// Whether the batch moves it.
    pub moves: bool,
    /// Its size before and after the batch ([`size`]).
    pub sizes: [u64; 2],
}

/// A thing's size in parts per million, as its field says it ([`crate::tree::F_SCALE`]).
pub fn size(field: Option<&Value>) -> u64 {
    let said = field.and_then(crate::tree::number);
    let over = said.and_then(|n| u64::try_from(n).ok()).filter(|n| *n > 0);
    over.unwrap_or(1_000_000)
}

/// Whether a door whose size goes from `sizes[0]` to `sizes[1]` still fills an opening whose width goes from `from` to
/// `to`, mm: each is written in whole numbers, so up to two millimetres of it are their rounding.
fn fills(from: i64, to: i64, sizes: [u64; 2]) -> bool {
    let [was, now] = sizes.map(i128::from);
    (i128::from(from) * now - i128::from(to) * was).abs() <= 2 * was
}

/// A set of the whole field would drop the rows of the links the same edit made before it.
pub const SET_FIRST: &str =
    "a set of a thing's openings comes before the new ones of the same edit";

/// What [`MISSING`] says of `link`.
pub fn not_here(link: Id) -> String {
    format!(
        "the opening {} is not here, or goes earlier in the batch",
        show(link)
    )
}

fn rows(v: Option<&Value>) -> &[Value] {
    match v {
        Some(Value::Array(rows)) => rows,
        _ => &[],
    }
}

/// The row of `link` in a field of rows.
fn row_of<'a>(field: Option<&'a Value>, link: &Value) -> Option<&'a [Value]> {
    rows(field).iter().find_map(|r| match r {
        Value::Array(r) if r.first() == Some(link) => Some(&r[..]),
        _ => None,
    })
}

/// What a door's hanging in an opening is told, the opening's `owner` being the door itself or not.
fn hangs(door: &str, itself: bool, wish: &str) -> Why {
    let words = match itself {
        true => format!(
            "this opening is a gate by itself ({door}): {wish} the gate, and its opening goes with it"
        ),
        false => format!("a door hangs in this opening ({door}): {wish} the door with it"),
    };
    (DOOR, words)
}

/// The owner's field number `field`, `now`, once `link`, of type `ty`, is taken away with its row; or why it is not.
/// `door`: what hangs in it, and whether that is the owner itself.
pub fn taken_out(
    (link, ty): (Id, &str),
    field: u64,
    now: Option<&Value>,
    door: Option<(String, bool)>,
) -> Result<Value, Why> {
    if ty.starts_with("souls:") {
        let words = "the engine's own links are not taken away by an edit";
        return Err(("edit.link", words.to_owned()));
    }
    if let Some((door, itself)) = door {
        return Err(hangs(&door, itself, "take away"));
    }
    if ty == DOORWAY && field != F_DOORWAYS {
        let words = format!("an opening's row is in field {F_DOORWAYS} of its owner");
        return Err((ROW, words));
    }
    let id = link.to_value();
    if row_of(now, &id).is_none() {
        let words = format!("{} has no row in that field of its owner", show(link));
        return Err((ROW, words));
    }
    Ok(now.map_or(Value::Array(Vec::new()), |now| without(now, link)))
}

/// The field `now` without the row of `link`.
pub fn without(now: &Value, link: Id) -> Value {
    let id = link.to_value();
    let stays = |r: &&Value| !matches!(r, Value::Array(r) if r.first() == Some(&id));
    Value::Array(rows(Some(now)).iter().filter(stays).cloned().collect())
}

/// Where an opening is: its place, its turn and its width, as its row says them; none for one the ground cannot read.
fn spot(row: &[Value]) -> Option<[i64; 4]> {
    let n = |k: usize| row.get(k).and_then(crate::tree::number);
    let at = [n(2)?, n(3)?, n(4)?, n(5)?];
    (at[3] > 0 && at.iter().all(|n| n.checked_mul(1000).is_some())).then_some(at)
}

/// Whether what a batch leaves in an owner's field of openings goes together: `was` and `now`, the field before and after;
/// `links`, the openings' links it owns after the batch; `gone`, those the batch takes away; `door`, what hangs in one,
/// as the batch leaves it.
pub fn go_together(
    was: Option<&Value>,
    now: Option<&Value>,
    links: &[Id],
    gone: &BTreeSet<Id>,
    door: &dyn Fn(Id) -> Option<Hung>,
) -> Result<(), Why> {
    for link in links {
        let id = link.to_value();
        let Some(row) = row_of(now, &id) else {
            let words = format!(
                "the opening {} would have no row left: take it away with its link, or keep its row",
                show(*link)
            );
            return Err((ROW, words));
        };
        let before = row_of(was, &id);
        if before == Some(row) {
            continue;
        }
        let Some(to) = spot(row) else {
            let words = format!(
                "the opening {}'s row is its link, a name, x, z, its turn and its width, whole numbers and the width over 0",
                show(*link)
            );
            return Err((ROW, words));
        };
        let from = before.and_then(spot);
        if from == Some(to) {
            continue;
        }
        if let Some(hung) = door(*link) {
            let (at, itself) = (&hung.door, hung.itself);
            let wider = from.is_some_and(|from| from[3] != to[3]);
            if wider && !itself && !from.is_some_and(|from| fills(from[3], to[3], hung.sizes)) {
                let words = format!(
                    "a door hangs in this opening ({at}) and fills it: its width stays, or the door is made as much larger with it"
                );
                return Err((DOOR, words));
            }
            let stays = from.is_some_and(|from| from[..3] == to[..3]);
            if itself || !(hung.moves || wider && stays) {
                return Err(hangs(at, itself, "move"));
            }
        }
    }
    let known: BTreeSet<Id> = links.iter().copied().collect();
    for r in rows(now) {
        let first = match r {
            Value::Array(r) => r.first(),
            _ => None,
        };
        let link = first.and_then(|v| crate::effects::read_id(v).ok());
        let stood = first.is_some_and(|v| row_of(was, v).is_some());
        let of_none = match link {
            Some(l) => !known.contains(&l) && (gone.contains(&l) || !stood),
            None => !stood,
        };
        if of_none {
            let which = link.map_or("a row".to_owned(), |l| format!("the row of {}", show(l)));
            let words =
                format!("{which} names no opening of this thing; a new one is made with its link");
            return Err((ROW, words));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::Name;
    use crate::ids::Scope;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }
    fn row(n: u64, x: u64, width: u64) -> Value {
        let kind = Value::Text(Name::new("eden:gate").unwrap());
        let mut r = vec![id(n).to_value(), kind];
        r.extend([x, 0, 0, width].map(Value::Uint));
        Value::Array(r)
    }
    fn field(rows: &[Value]) -> Value {
        Value::Array(rows.to_vec())
    }
    fn name<T>(r: Result<T, Why>) -> Option<&'static str> {
        r.err().map(|(name, _)| name)
    }

    #[test]
    fn an_opening_goes_with_its_row_and_the_others_keep_their_order() {
        let now = field(&[row(1, 0, 900), row(2, 5, 900), row(3, 9, 900)]);
        let left = taken_out((id(2), DOORWAY), F_DOORWAYS, Some(&now), None).unwrap();
        assert_eq!(left, field(&[row(1, 0, 900), row(3, 9, 900)]));
        // Without a row, the engine's own, and one a door hangs in.
        assert_eq!(
            name(taken_out((id(4), DOORWAY), F_DOORWAYS, Some(&now), None)),
            Some(ROW)
        );
        assert_eq!(
            name(taken_out((id(4), DOORWAY), F_DOORWAYS, None, None)),
            Some(ROW)
        );
        let other = taken_out((id(2), DOORWAY), 21, Some(&now), None);
        assert_eq!(name(other), Some(ROW));
        let own = taken_out((id(2), "souls:member"), F_DOORWAYS, Some(&now), None);
        assert_eq!(name(own), Some("edit.link"));
        let door = Some(("a door".to_owned(), false));
        assert_eq!(
            name(taken_out((id(2), DOORWAY), F_DOORWAYS, Some(&now), door)),
            Some(DOOR)
        );
    }

    #[test]
    fn links_and_rows_go_together() {
        let was = field(&[row(1, 0, 900), row(2, 5, 900)]);
        let (both, none) = ([id(1), id(2)], BTreeSet::new());
        let free = |_: Id| None;
        let ask = |now: &Value| go_together(Some(&was), Some(now), &both, &none, &free);
        // Moved and wider, with nothing in it; not for a width of 0, a row lost, a row of no link.
        assert_eq!(ask(&field(&[row(1, 3, 1200), row(2, 5, 900)])), Ok(()));
        assert_eq!(
            name(ask(&field(&[row(1, 3, 0), row(2, 5, 900)]))),
            Some(ROW)
        );
        assert_eq!(name(ask(&field(&[row(1, 0, 900)]))), Some(ROW));
        assert_eq!(name(ask(&field(&[]))), Some(ROW));
        let more = field(&[row(1, 0, 900), row(2, 5, 900), row(3, 9, 900)]);
        assert_eq!(name(ask(&more)), Some(ROW));
        // A row that named no link before the batch is not this batch's.
        let one = [id(1)];
        assert_eq!(
            go_together(Some(&was), Some(&was), &one, &none, &free),
            Ok(())
        );
        let gone = BTreeSet::from([id(2)]);
        let back = go_together(Some(&was), Some(&was), &one, &gone, &free);
        assert_eq!(name(back), Some(ROW));
    }

    #[test]
    fn a_door_goes_with_its_opening() {
        let was = field(&[row(1, 0, 900)]);
        let (one, none) = ([id(1)], BTreeSet::new());
        let sized = |now: Value, itself: bool, moves: bool, sizes: [u64; 2]| {
            let door = |_: Id| {
                Some(Hung {
                    door: "a door".to_owned(),
                    itself,
                    moves,
                    sizes,
                })
            };
            name(go_together(Some(&was), Some(&now), &one, &none, &door))
        };
        let one_size = [1_000_000; 2];
        let ask = |now: Value, itself: bool, moves: bool| sized(now, itself, moves, one_size);
        assert_eq!(ask(field(&[row(1, 0, 900)]), false, false), None);
        assert_eq!(ask(field(&[row(1, 3, 900)]), false, false), Some(DOOR));
        assert_eq!(ask(field(&[row(1, 3, 900)]), false, true), None);
        assert_eq!(ask(field(&[row(1, 0, 1200)]), false, true), Some(DOOR));
        assert_eq!(ask(field(&[row(1, 3, 900)]), true, true), Some(DOOR));
        // Made wider with a door as much larger, where it is or moved with it; not with one that grows otherwise.
        let larger = [1_000_000, 1_300_000];
        let wide = || field(&[row(1, 0, 1170)]);
        assert_eq!(sized(wide(), false, false, larger), None);
        assert_eq!(sized(field(&[row(1, 3, 1171)]), false, true, larger), None);
        let away = sized(field(&[row(1, 3, 1170)]), false, false, larger);
        assert_eq!(away, Some(DOOR));
        let other = sized(wide(), false, true, [1_000_000, 1_500_000]);
        assert_eq!(other, Some(DOOR));
        assert_eq!(sized(wide(), false, true, one_size), Some(DOOR));
        assert_eq!(size(None), 1_000_000);
        assert_eq!(size(Some(&Value::Uint(1_300_000))), 1_300_000);
    }
}
