//! Things that are of use only on deep water (`content/kinds`: a `vehicle` or a `ride` whose `ground` is `deep_water`, a
//! library's or a creator's own), and where an edit or an undo leaves them (#11169). One that lies where nothing floats it
//! is driven nowhere, and one that lies too far out is boarded by nobody. Its receipt says so at once, with the nearest
//! spot where it would be right: water that floats all of it, nothing else there, and, where such a spot is near enough,
//! ground beside it that one boards it from by the rules that judge it where it is ([`crate::places::file`]).
//!
//! Looked for off the clock alone, and only for what lies wrong ([`crate::edit_places::Projection`]).

use std::sync::Arc;

use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use sim::courses::punts::{FLOAT_DEPTH, Hull, clear_at, floats_at};
use sim::slots::PlaceAt;

use crate::courses::Waters;
use crate::edit_places::metres;

/// How far such a spot is looked for, µm.
const FAR: i64 = 300_000_000;
/// How much farther than the nearest water one is looked for that is boarded from its bank too, µm.
const FARTHER: i64 = 60_000_000;
/// How close to each other the spots lie that are looked at, µm.
const PITCH: i64 = 500_000;
/// Of how many spots, near dry ground, it is asked whether its places are boarded there.
const ASKED: usize = 60;
/// The most things that a receipt's words name so; the rest are counted.
const SAID: usize = 3;

/// What a receipt names beside its words when a thing that needs deep water lies where there is none.
pub const NO_WATER: &str = "souls:no-water";

/// Whether a thing of `entry` is of use only on deep water.
pub fn needs_water(entry: &Json) -> bool {
    let on = |part: &str| entry.get(part)?.get("ground")?.str();
    ["vehicle", "ride"].map(on).contains(&Some("deep_water"))
}

/// A thing that needs deep water, as an edit or an undo leaves it on the open ground.
pub struct Lies {
    pub id: Id,
    /// Its kind in words.
    pub kind: String,
    pub at: Vec3,
    pub turn: Quat,
    pub hull: Hull,
    pub waters: Arc<Waters>,
}

/// One of them that lies wrong, as a receipt says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    kind: String,
    /// Whether nothing floats it where it lies; else it floats there, and nobody can board it.
    pub dry: bool,
    /// The nearest spot where it would be right, µm (x and z), and how far that is; none within [`FAR`].
    to: Option<([i64; 2], i64)>,
}

impl Lies {
    /// `thing` of `entry` with its place, on the open ground whose `waters` those are; none for what needs no water.
    pub fn of(
        (tree, thing): (&Tree, Id),
        entry: &Json,
        waters: &Arc<Waters>,
        kind: String,
    ) -> Option<Lies> {
        let place = tree.node(tree.handle(thing)?)?.place()?;
        let needs = needs_water(entry).then(|| crate::hulls::size(tree, Some(entry), thing))?;
        Some(Lies {
            id: thing,
            kind,
            at: place.position,
            turn: place.orientation,
            hull: needs?,
            waters: Arc::clone(waters),
        })
    }

    fn level(&self, x: i64, z: i64) -> Option<i64> {
        floats_at(&self.waters.0, self.waters.1.as_ref(), x, z)
    }

    /// Whether nothing floats it where it lies.
    pub fn dry(&self) -> bool {
        self.level(self.at.x, self.at.z).is_none()
    }

    /// The level of the water at (x, z) that floats all of it as it is turned.
    fn floats(&self, x: i64, z: i64) -> Option<i64> {
        let level = self.level(x, z)?;
        let [half, front] = self.hull.half;
        let ends = [-1, 0, 1].into_iter();
        let mut rim = ends.flat_map(|a| [-1, 0, 1].map(|b| Vec3::new(a * half, 0, b * front)));
        rim.all(|p| {
            let p = self.turn.rotate(p).ok();
            p.is_some_and(|p| self.level(x + p.x, z + p.z) == Some(level))
        })
        .then_some(level)
    }

    /// What is wrong with where it lies: it is dry, or it has places to board and none that anybody gets to. `places`: as
    /// its entry declares them, each with its boarding reach. `None` when it is right.
    pub fn wrong(
        &self,
        view: &sim::walk::town::View<'_>,
        places: &[(PlaceAt, i64)],
        nobody: bool,
        awaited: &dyn Fn() -> bool,
    ) -> Option<Wrong> {
        let dry = self.dry();
        (dry || nobody).then(|| Wrong {
            kind: self.kind.clone(),
            dry,
            to: self.nearest(view, places, dry, awaited),
        })
    }

    /// The nearest spot where it floats and is boarded; for a `dry` one the nearest where it floats, when none is found
    /// near that.
    fn nearest(
        &self,
        view: &sim::walk::town::View<'_>,
        places: &[(PlaceAt, i64)],
        dry: bool,
        awaited: &dyn Fn() -> bool,
    ) -> Option<([i64; 2], i64)> {
        let ground = view.ground();
        let boards = |at: Vec3| {
            let by = Vec3::new(at.x - self.at.x, at.y - self.at.y, at.z - self.at.z);
            places
                .iter()
                .filter(|(_, reach)| *reach > 0)
                .map(move |(p, reach)| {
                    let mut p = p.clone();
                    p.point = Vec3::new(p.point.x + by.x, p.point.y + by.y, p.point.z + by.z);
                    (p, *reach)
                })
        };
        let boarded = places.iter().any(|(_, reach)| *reach > 0);
        let ahead = self.turn.rotate(Vec3::new(0, 0, 1_000_000)).ok()?;
        let long = self.hull.half[0] + self.hull.half[1];
        let free = |at: Vec3| {
            let bb = [at.x - long, at.z - long, at.x + long, at.z + long];
            let there = view.ground_solids_near(bb, self.id);
            let there: Vec<_> = there.iter().collect();
            clear_at(at, [at.x + ahead.x, at.z + ahead.z], self.hull, &there)
        };
        let (mut boxes, mut floors) = (crate::places::Boxes::default(), Default::default());
        let (mut first, mut asked) = (None, 0);
        let mut out = PITCH;
        while out <= FAR {
            if first.is_some_and(|(_, far)| out > far + FARTHER) || !awaited() {
                break;
            }
            // About as close to each other round it as from ring to ring; far off, the rings lie farther apart.
            let turns = (out * 7 / PITCH).clamp(16, 128);
            for k in 0..turns {
                let d = Quat::from_yaw_mdeg(k * 360_000 / turns).ok()?;
                let d = d.rotate(Vec3::new(0, 0, out)).ok()?;
                let (x, z) = (self.at.x + d.x, self.at.z + d.z);
                let Some(level) = self.floats(x, z) else {
                    continue;
                };
                let at = Vec3::new(x, level, z);
                if first.is_some() || !dry {
                    let near = |(p, reach): (PlaceAt, i64)| view.dry_near(p.floor, p.point, reach);
                    if !boarded || !boards(at).any(near) {
                        continue;
                    }
                }
                if !free(at) {
                    continue;
                }
                let mut file = |(mut p, reach): (PlaceAt, i64)| {
                    crate::places::file(
                        view,
                        ground,
                        &mut p,
                        reach,
                        (&mut boxes, Some(&mut floors)),
                    )
                };
                if !boarded || boards(at).any(&mut file) {
                    return Some(([x, z], out));
                }
                if dry {
                    first.get_or_insert(([x, z], out));
                }
                asked += 1;
                if asked >= ASKED {
                    return first;
                }
            }
            out += PITCH.max(out / 40);
        }
        first
    }
}

/// Where it would be right, in words.
fn spot(w: &Wrong) -> String {
    match w.to {
        Some(([x, z], far)) => format!(
            "nearest spot for it: x {}, z {}, {} m from there",
            metres(x),
            metres(z),
            metres(far)
        ),
        None => format!("no spot for it within {} m", FAR / 1_000_000),
    }
}

/// The nearest spot for a thing that floats where nobody can board it, in words ([`crate::edit_places::nobody_boards`]).
pub fn afloat(w: Option<&Wrong>) -> Option<String> {
    w.filter(|w| !w.dry).map(spot)
}

/// `wrong`, the things that an edit or an undo leaves where there is no water for them, by what each goes by (none: it is
/// new, and only looked at), in words for whoever asked for it, and the name they go by ([`NO_WATER`]). `None` for none.
pub fn no_water<'a>(
    wrong: impl Iterator<Item = (Option<Id>, &'a Wrong)>,
) -> Option<(&'static str, String)> {
    let mut said: Vec<String> = wrong
        .filter(|(_, w)| w.dry)
        .map(|(id, w)| {
            let id = id.map_or_else(String::new, |id| {
                format!(" {}", replica::world_model::show(id))
            });
            format!("the {}{id}, {}", w.kind, spot(w))
        })
        .collect();
    let more = said.len().saturating_sub(SAID);
    if more > 0 {
        said.truncate(SAID);
        said.push(format!("{more} more"));
    }
    (!said.is_empty()).then(|| {
        let words = format!(
            "of use only on water at least {} mm deep, and there is none where it lies: {}; next: move each to such water",
            FLOAT_DEPTH / 1_000,
            said.join("; ")
        );
        (NO_WATER, words)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::rules::json;

    /// By what an entry says, whatever its kind is called.
    #[test]
    fn what_needs_deep_water_is_read_from_its_entry() {
        let needs = |text: &str| needs_water(&json::parse(text).unwrap());
        assert!(needs(
            r#"{"kind":"yard:hat","vehicle":{"ground":"deep_water"}}"#
        ));
        assert!(needs(
            r#"{"kind":"yard:hat","ride":{"ground":"deep_water"}}"#
        ));
        assert!(!needs(
            r#"{"kind":"eden:canoe","vehicle":{"ground":"level"}}"#
        ));
        assert!(!needs(r#"{"kind":"eden:canoe"}"#));
    }

    #[test]
    fn a_receipt_names_three_and_counts_the_rest() {
        let one = |dry, to| Wrong {
            kind: "canoe".into(),
            dry,
            to,
        };
        let right = one(true, Some(([8_500_000, -2_000_000], 18_250_000)));
        let (name, words) = no_water([(None, &right)].into_iter()).unwrap();
        assert_eq!(name, NO_WATER);
        assert!(
            words.contains("the canoe, nearest spot for it: x 8.50, z -2.00, 18.25 m from there"),
            "{words}"
        );
        let far = one(true, None);
        let (_, words) = no_water([(None, &far); 5].into_iter()).unwrap();
        assert!(
            words.contains("no spot for it within 300 m; 2 more"),
            "{words}"
        );
        let out = one(false, None);
        assert_eq!(no_water([(None, &out)].into_iter()), None);
        assert_eq!(afloat(Some(&far)), None);
        assert!(afloat(Some(&out)).is_some());
    }
}
