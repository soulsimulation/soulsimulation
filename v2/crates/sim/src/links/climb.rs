//! A climb along a ladder link as a line of holds (#5563): the ladder's rungs, and when each of the body's hands and
//! feet takes one, for the move record a climb is published with (`replica::moves::HoldLine`), as a climb into a
//! place is ([`crate::slots::holds`], whose `contacts` and `holding` work it out here too). No code here names a kind.
//!
//! - **Where the rungs are.** The ladder's saved holds, or, if the field is missing, those of a unique matching
//!   ladder in its entry ([`KindHolds`]). With
//!   none given, the first is [`FIRST_RUNG`] up the ladder and the next each [`RUNG`] on, on its face.
//! - **The body's line.** A face's rungs are climbed straight up at the ladder's foot, in front of the face; a ladder
//!   that leans is climbed along its slope. Either way the feet reach a rung when the body is at its height on the
//!   line. Holds higher than the line's top are for hands only.
//! - **The ends.** The foot of the ladder and the landing are points of the line too: both feet are on the one at the
//!   start and on the other at the end. Between the rungs and the landing the body crosses a stride or so: going up, one
//!   foot takes the landing half way across and the other as it lands; going down, one takes the highest rung half way
//!   across and the other as the body is over the ladder. The hands hold rungs in reach of one standing at the landing's
//!   height as the body leaves the ladder, and only on the ladder's side of half way.

use replica::encode::Name;
use replica::ids::Id;
use replica::moves::{Contact, HoldLine};
use replica::pose::Vec3;
use replica::time::Micros;

use crate::slots::holds::{self, HandReach, ON_HOLD, along};

/// How far up a ladder its first rung is, µm, and how far apart its rungs are, when its entry gives none.
pub const FIRST_RUNG: i64 = 250_000;
pub const RUNG: i64 = 350_000;

/// A rung this near under the landing's height, µm, takes no foot: the landing does.
const UNDER_TOP: i64 = 50_000;

/// A ladder as one body crosses it, in the frame it crosses in, µm: the line from where it sets out to where it lands,
/// and the ladder's rungs, foot to top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Climb {
    pub line: Vec<Vec3>,
    pub holds: Vec<Vec3>,
}

/// The rungs of a ladder whose entry gives none, µm, on `line` (foot to top, as it is climbed) up to `top`: along the
/// slope of one that leans; on the face, the next point after the rise, of one climbed straight up in front of it.
pub fn rungs(line: &[Vec3], top: i64) -> Vec<Vec3> {
    let Some((lo, hi)) = rise(line) else {
        return Vec::new();
    };
    let (foot, up) = (line[lo], line[hi]);
    let off = match line.get(hi + 1) {
        Some(face) if (foot.x, foot.z) == (up.x, up.z) => (face.x - up.x, face.z - up.z),
        _ => (0, 0),
    };
    let to = along(line);
    (0..)
        .map(|k| to[lo] + FIRST_RUNG + k * RUNG)
        .take_while(|&d| d < to[hi])
        .map(|d| point(line, &to, d))
        .filter(|p| p.y + UNDER_TOP < top)
        .map(|p| Vec3::new(p.x + off.0, p.y, p.z + off.1))
        .collect()
}

/// The part of `line` that rises, as the indices of its first and last point.
fn rise(line: &[Vec3]) -> Option<(usize, usize)> {
    let lo = line.windows(2).position(|w| w[1].y > w[0].y)?;
    let n = line[lo..]
        .windows(2)
        .take_while(|w| w[1].y > w[0].y)
        .count();
    Some((lo, lo + n))
}

/// The point `d` µm along `line`, whose points are `to` along it.
fn point(line: &[Vec3], to: &[i64], d: i64) -> Vec3 {
    let k = to
        .windows(2)
        .position(|w| d <= w[1])
        .unwrap_or(to.len().saturating_sub(2));
    let (a, b, all) = (line[k], line[k + 1], (to[k + 1] - to[k]).max(1));
    let at =
        |a: i64, b: i64| a + (i128::from(b - a) * i128::from(d - to[k]) / i128::from(all)) as i64;
    Vec3::new(at(a.x, b.x), at(a.y, b.y), at(a.z, b.z))
}

/// How far along `line`, whose points are `to` along it, the point of it nearest `p` is, µm.
fn nearest(line: &[Vec3], to: &[i64], p: Vec3) -> i64 {
    let v = |a: Vec3, b: Vec3| [b.x - a.x, b.y - a.y, b.z - a.z].map(i128::from);
    let dot = |a: [i128; 3], b: [i128; 3]| -> i128 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
    line.windows(2)
        .zip(to.windows(2))
        .map(|(w, t)| {
            let (ab, ap) = (v(w[0], w[1]), v(w[0], p));
            let (l2, all) = (dot(ab, ab).max(1), i128::from(t[1] - t[0]));
            let d = t[0] + (dot(ab, ap).clamp(0, l2) * all / l2) as i64;
            let q = v(point(line, to, d), p);
            (dot(q, q), d)
        })
        .min()
        .map_or(0, |(_, d)| d)
}

/// The holds the kind of the thing that ladder link `link` is of gives it now, µm, in the ladder's own frame: none where
/// it gives none, or where the ladder is not its kind's. A row is written when its thing is placed, and the kind's text
/// can change after it (#9283), so the world says this from its entries whenever a climb begins
/// ([`crate::walk::town::Town::kind_holds`]).
pub type KindHolds = dyn Fn(&replica::tree::Tree, Id) -> Option<Vec<Vec3>> + Send + Sync;

impl Climb {
    fn up(&self) -> bool {
        self.line.last().map(|p| p.y) > self.line.first().map(|p| p.y)
    }

    /// How far along the line, from where the crossing sets out, a body at `p` is, µm.
    pub fn along(&self, p: Vec3) -> i64 {
        nearest(&self.line, &along(&self.line), p)
    }

    /// When a body at `p` at `now` that goes on at `speed` µm a second lands.
    pub fn lands(&self, p: Vec3, now: Micros, speed: i64) -> Micros {
        let to = along(&self.line);
        after(
            now,
            to.last().unwrap_or(&0) - nearest(&self.line, &to, p),
            speed,
        )
    }

    /// The line of holds of a body at `p` at `now`, on `on`'s frame, and each limb's contacts from now on: as it goes on
    /// along the line at `speed` µm a second, or, with no speed, as it stays where it is. None when the line does not
    /// rise.
    #[allow(clippy::too_many_arguments)]
    pub fn contacts(
        &self,
        on: Id,
        p: Vec3,
        speed: Option<i64>,
        reach: HandReach,
        legs: &[Name],
        hands: &[Name],
        now: Micros,
    ) -> Option<HoldLine> {
        // Upward, whichever way the body goes: the line, and each point's place along it.
        let mut line = self.line.clone();
        if !self.up() {
            line.reverse();
        }
        let to = along(&line);
        let (lo, hi) = rise(&line)?;
        let (top, place) = (line[hi].y, *line.last()?);
        let foot = match self.holds.first() {
            Some(h) => (lo..hi).rev().find(|&k| line[k].y < h.y)?,
            None => lo,
        };
        // Each point the feet take, where the body is on the line then, and where the foot goes: the ladder's foot, then
        // each rung under the landing. The rungs above are the hands'.
        let mut feet = vec![(line[foot], line[foot])];
        let mut grips = Vec::new();
        for &h in &self.holds {
            let k = (foot..hi).find(|&k| line[k].y <= h.y && h.y <= line[k + 1].y);
            match k.filter(|_| h.y < top - UNDER_TOP) {
                Some(k) => {
                    let (a, b) = (line[k], line[k + 1]);
                    let at = |u: i64, v: i64| {
                        u + (i128::from(v - u) * i128::from(h.y - a.y)
                            / i128::from((b.y - a.y).max(1))) as i64
                    };
                    feet.push((Vec3::new(at(a.x, b.x), h.y, at(a.z, b.z)), h));
                }
                None if h.y >= top - UNDER_TOP => grips.push(h),
                None => {}
            }
        }
        let here = nearest(&line, &to, p);
        let when = |s: i64| after(now, (s - here).abs(), speed.unwrap_or(1));
        let up = self.up();
        // Going up, the rungs under the body are behind it: the line starts at the one its feet are on.
        if up && speed.is_some() {
            let on = feet
                .iter()
                .rposition(|(b, _)| nearest(&line, &to, *b) <= here + ON_HOLD)
                .unwrap_or(0);
            feet.drain(..on);
        }
        let body: Vec<Vec3> = feet.iter().map(|(b, _)| *b).collect();
        let mut out = if speed.is_some() {
            // Before the ladder's foot the body only walks up to it.
            let (from, start) = if up && here < to[foot] {
                (line[foot], when(to[foot]))
            } else if !up && body.last().is_some_and(|b| p.y > b.y + ON_HOLD) {
                // Over the highest rung its feet are on the landing still.
                (Vec3::new(p.x, place.y, p.z), now)
            } else {
                (p, now)
            };
            let end = if up { place } else { line[foot] };
            // The way `contacts` measures, point by point, and when the body is at each on its own line.
            let mut way = vec![(from, start)];
            let reached = |b: &Vec3| (*b, when(nearest(&line, &to, *b)).max(start));
            if up {
                way.extend(body.iter().map(|b| {
                    let behind = nearest(&line, &to, *b) <= here;
                    if behind { (*b, start) } else { reached(b) }
                }));
            } else {
                let under = |b: &&Vec3| b.y < from.y - ON_HOLD;
                way.extend(body.iter().rev().filter(under).map(reached));
            }
            way.push(reached(&end));
            let far = along(&way.iter().map(|w| w.0).collect::<Vec<_>>());
            let at = |d: i64| {
                let k = far.iter().position(|&f| f >= d).unwrap_or(far.len() - 1);
                way[k].1
            };
            let mut got = holds::contacts(
                on, &body, &grips, place, from, end, up, false, reach, legs, hands, start, &at,
            );
            let mid = when(to[hi] + (to[to.len() - 1] - to[hi]) / 2);
            if up {
                // Both feet start on the point they are on; `contacts` gives it to one.
                let first = got.contacts.clone();
                for leg in legs {
                    if !first.iter().any(|c| c.limb == *leg && c.at <= start) {
                        got.contacts.push(Contact {
                            at: start,
                            limb: leg.clone(),
                            hold: Some(0),
                        });
                    }
                }
                // One foot takes the landing half way across: the one that has been on its rung longer.
                let (land, last) = (way[way.len() - 1].1, u32::try_from(got.line.len() - 1).ok());
                let since = |leg: &Name| {
                    first
                        .iter()
                        .rfind(|c| c.limb == *leg && c.at < land)
                        .map(|c| c.at)
                };
                if let Some(leg) = legs.iter().min_by_key(|l| since(l))
                    && let Some(c) = got
                        .contacts
                        .iter_mut()
                        .find(|c| c.limb == *leg && c.at == land && c.hold == last)
                {
                    c.at = mid.clamp(since(leg).unwrap_or(start), land);
                }
                got.contacts.sort_by_key(|c| c.at);
            } else if here > to[hi]
                && let Some(k) = got
                    .contacts
                    .iter()
                    .position(|c| c.at > start && legs.contains(&c.limb))
            {
                // One foot takes the highest rung half way across, the other as the body is over the ladder.
                let first = &mut got.contacts[k];
                first.at = first.at.min(mid);
                let (leg, hold) = (first.limb.clone(), first.hold);
                for other in legs.iter().filter(|l| **l != leg) {
                    got.contacts.push(Contact {
                        at: when(to[hi]),
                        limb: other.clone(),
                        hold,
                    });
                }
                got.contacts.sort_by_key(|c| c.at);
            }
            got
        } else {
            holds::holding(
                on,
                &body,
                &grips,
                place,
                p,
                None,
                reach,
                legs,
                hands,
                now,
                &|_| now,
            )
        };
        for (at, (_, foot)) in out.line.iter_mut().zip(&feet) {
            *at = *foot;
        }
        if speed.is_some() && hi + 1 < line.len() && (here < to[hi]) == up {
            let mid = when(to[hi] + (to[to.len() - 1] - to[hi]) / 2);
            let over = feet
                .last()
                .map_or(place, |(_, f)| Vec3::new(f.x, place.y, f.z));
            let pts = &out.line[..out.line.len() - 1];
            let grip: Vec<Option<u32>> = reach
                .grip(pts, feet.len(), over, hands.len())
                .into_iter()
                .map(|k| k.and_then(|k| u32::try_from(k).ok()))
                .collect();
            cross_hands(&mut out.contacts, hands, &grip, up, when(to[hi]), mid);
        }
        Some(out)
    }
}

/// The hands of a body crossing between the top of its ladder and the landing, which hold `grip` there. Going up each
/// takes its own as the body comes off the rungs at `top` (one that holds one of them already stays) and lets go half way
/// across, at `mid`; going down a free hand takes its own at `mid`.
fn cross_hands(
    contacts: &mut Vec<Contact>,
    hands: &[Name],
    grip: &[Option<u32>],
    up: bool,
    top: Micros,
    mid: Micros,
) {
    if up {
        contacts.retain(|c| c.at <= top || !hands.contains(&c.limb));
    }
    let at = if up { top } else { mid };
    let holds = |hand: &Name| {
        let last = contacts.iter().rfind(|c| c.limb == *hand && c.at <= at);
        last.and_then(|c| c.hold)
    };
    let now: Vec<Option<u32>> = hands.iter().map(holds).collect();
    let mut free: Vec<u32> = grip.iter().flatten().copied().collect();
    free.retain(|k| !now.contains(&Some(*k)));
    for (hand, now) in hands.iter().zip(&now) {
        let stays = if up {
            grip.contains(now)
        } else {
            now.is_some()
        };
        if !stays && !free.is_empty() {
            contacts.push(Contact {
                at,
                limb: hand.clone(),
                hold: Some(free.remove(0)),
            });
        }
        if up {
            contacts.push(Contact {
                at: mid,
                limb: hand.clone(),
                hold: None,
            });
        }
    }
    contacts.sort_by_key(|c| c.at);
}

/// `d` µm on from `now` at `speed` µm a second.
fn after(now: Micros, d: i64, speed: i64) -> Micros {
    let us = i128::from(d.max(0)) * 1_000_000 / i128::from(speed.max(1));
    now.saturating_add(Micros::try_from(us).unwrap_or(Micros::MAX))
}

/// `line` cut short at `now`, the body off the ladder before it landed: what comes after is dropped and every limb that
/// holds lets go.
pub fn cut(line: &HoldLine, now: Micros) -> HoldLine {
    let mut out = line.clone();
    out.contacts.retain(|c| c.at <= now);
    let limbs: std::collections::BTreeSet<Name> =
        out.contacts.iter().map(|c| c.limb.clone()).collect();
    out.contacts.extend(limbs.into_iter().map(|limb| Contact {
        at: now,
        limb,
        hold: None,
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    const S: i64 = 1_000_000;

    fn mm(p: [i64; 3]) -> Vec3 {
        Vec3::new(p[0] * 1_000, p[1] * 1_000, p[2] * 1_000)
    }
    fn names(n: [&str; 2]) -> Vec<Name> {
        n.map(|n| Name::new(n).unwrap()).to_vec()
    }
    /// Up a face 400 mm before the body, 1.5 m, no rungs of its own.
    fn face() -> Climb {
        let line = [[0, 0, 0], [0, 1_500, 0], [0, 1_500, 400], [0, 1_500, 900]].map(mm);
        Climb {
            holds: rungs(&line, 1_500_000),
            line: line.to_vec(),
        }
    }
    fn read(c: &Climb, p: Vec3, speed: Option<i64>, now: Micros) -> HoldLine {
        let on = Id::new(Scope([1; 16]), 1).unwrap();
        let reach = HandReach::of(crate::slots::STANDARD_BUILD);
        let legs = names(["souls:leg-left", "souls:leg-right"]);
        let hands = names(["souls:hand-left", "souls:hand-right"]);
        c.contacts(on, p, speed, reach, &legs, &hands, now).unwrap()
    }
    /// What each limb holds after `t`.
    fn held(l: &HoldLine, t: Micros) -> std::collections::BTreeMap<&str, Option<u32>> {
        let mut out = std::collections::BTreeMap::new();
        for c in l.contacts.iter().filter(|c| c.at <= t) {
            out.insert(c.limb.as_str(), c.hold);
        }
        out
    }

    #[test]
    fn a_face_with_no_rungs_of_its_own_has_one_each_350_mm_from_250() {
        let holds: Vec<_> = face()
            .holds
            .iter()
            .map(|h| (h.y / 1_000, h.z / 1_000))
            .collect();
        assert_eq!(holds, [(250, 400), (600, 400), (950, 400), (1_300, 400)]);
    }

    #[test]
    fn a_rung_exactly_fifty_mm_below_the_landing_is_for_hands_only() {
        let mut c = face();
        let rung = mm([0, 1450, 400]);
        c.holds.push(rung);
        let l = read(&c, c.line[0], Some(S), 0);
        let grip = l.line.iter().position(|p| *p == rung).unwrap() as u32;
        let takers: Vec<_> = l.contacts.iter().filter(|x| x.hold == Some(grip)).collect();
        assert!(!takers.is_empty());
        assert!(takers.iter().all(|x| x.limb.as_str().contains("hand")));
    }

    #[test]
    fn a_short_ladder_publishes_just_its_foot_and_landing_in_both_directions() {
        let line = [[0, 0, 0], [0, 200, 0], [0, 200, 400]].map(mm);
        let mut c = Climb {
            holds: rungs(&line, 200_000),
            line: line.to_vec(),
        };
        assert!(c.holds.is_empty());
        for _ in 0..2 {
            let l = read(&c, c.line[0], Some(S), 0);
            assert_eq!(l.line, [line[0], line[2]]);
            let final_holds = held(&l, S);
            for foot in ["souls:leg-left", "souls:leg-right"] {
                assert_eq!(final_holds[foot], c.up().then_some(1));
            }
            c.line.reverse();
        }
    }

    #[test]
    fn each_foot_takes_its_rung_as_the_body_is_at_its_height_and_both_land() {
        let c = face();
        let l = read(&c, c.line[0], Some(S), 0);
        let feet: Vec<_> = (l.contacts.iter())
            .filter(|c| c.limb.as_str().contains("leg"))
            .map(|c| (c.at, c.hold.unwrap()))
            .collect();
        // 1 m/s: the rungs at 0.25 to 1.3 s, one foot on the landing half way across, the other as it lands.
        let want = [
            (0, 0),
            (0, 0),
            (250_000, 1),
            (600_000, 2),
            (950_000, 3),
            (1_300_000, 4),
            (1_950_000, 5),
            (2_400_000, 5),
        ];
        assert_eq!(feet, want);
        assert_eq!(c.lands(c.line[0], 0, S), 2_400_000);
    }

    /// Over the top the hands hold rungs in reach of one standing on the landing, and only on the ladder's side of half way
    /// across: a short body never bows to a rung behind it.
    #[test]
    fn the_hands_leave_the_rungs_half_way_to_the_landing() {
        let mut c = face();
        c.holds
            .extend((0..6).map(|k| mm([0, 1_650 + 350 * k, 400])));
        let on = Id::new(Scope([1; 16]), 1).unwrap();
        let short = replica::kinds::sizes::Build {
            height_mm: 1_500,
            ..crate::slots::STANDARD_BUILD
        };
        let legs = names(["souls:leg-left", "souls:leg-right"]);
        let hands = names(["souls:hand-left", "souls:hand-right"]);
        let go = |c: &Climb| {
            let r = HandReach::of(short);
            c.contacts(on, c.line[0], Some(S), r, &legs, &hands, 0)
                .unwrap()
        };
        let over = |l: &HoldLine, t| {
            let held = held(l, t);
            ["souls:hand-left", "souls:hand-right"]
                .map(|h| held[h].map(|k| l.line[k as usize].y / 1_000 - 1_500))
        };
        let up = go(&c);
        let mut there = over(&up, 1_500_000);
        there.sort();
        assert_eq!(there, [Some(850), Some(1_200)], "off the rungs: {up:?}");
        assert_eq!(over(&up, 1_950_000), [None, None], "half way across");
        c.line.reverse();
        let down = go(&c);
        assert_eq!(over(&down, 400_000), [None, None]);
        let mut there = over(&down, 450_000);
        there.sort();
        assert_eq!(there, [Some(850), Some(1_200)], "half way across: {down:?}");
    }

    /// Down again: over the edge backwards, both feet on the highest rung before the body goes down past it.
    #[test]
    fn a_climb_down_starts_with_both_feet_on_the_highest_rung() {
        let c = Climb {
            line: face().line.into_iter().rev().collect(),
            holds: face().holds,
        };
        let l = read(&c, c.line[0], Some(S), 0);
        let feet: Vec<_> = (l.contacts.iter())
            .filter(|c| c.limb.as_str().contains("leg"))
            .filter_map(|c| Some((c.at, c.hold?)))
            .collect();
        let want = [
            (0, 5),
            (0, 5),
            (450_000, 4),
            (900_000, 4),
            (1_450_000, 3),
            (1_800_000, 2),
            (2_150_000, 1),
            (2_400_000, 0),
        ];
        assert_eq!(feet, want);
    }

    /// Held up part-way: feet and hands stay on the rungs there, and as it goes on it starts from the one it is on.
    #[test]
    fn a_body_held_up_keeps_its_rungs_and_goes_on_from_them() {
        let c = face();
        let p = mm([0, 700, 0]);
        let l = read(&c, p, None, 5 * S);
        assert!(l.contacts.iter().all(|c| c.at == 5 * S), "{l:?}");
        let on =
            |l: &HoldLine, limb: &str, t| held(l, t)[limb].map(|k| l.line[k as usize].y / 1_000);
        assert_eq!(on(&l, "souls:leg-left", 9 * S), Some(600));
        assert_eq!(on(&l, "souls:leg-right", 9 * S), Some(600));
        assert!(
            on(&l, "souls:hand-left", 9 * S).max(on(&l, "souls:hand-right", 9 * S)) > Some(700)
        );
        let l = read(&c, p, Some(S), 7 * S);
        assert_eq!(on(&l, "souls:leg-left", 7 * S), Some(600));
        assert_eq!(on(&l, "souls:leg-right", 7 * S), Some(600));
        assert!(
            l.line.iter().all(|h| h.y >= 600_000),
            "the rungs behind it are gone: {l:?}"
        );
        assert_eq!(l.contacts.last().unwrap().at, 7 * S + 1_700_000);
    }

    #[test]
    fn a_climb_cut_short_drops_what_was_to_come_and_lets_go() {
        let c = face();
        let l = cut(&read(&c, c.line[0], Some(S), 0), 700_000);
        assert!(l.contacts.iter().all(|c| c.at <= 700_000));
        assert!(held(&l, 700_000).values().all(Option::is_none), "{l:?}");
        assert!(held(&l, 650_000).values().any(Option::is_some));
    }
}
