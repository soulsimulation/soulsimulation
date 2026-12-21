//! #9131: who holds a load at every tick of a way.
//!
//! A load on a way (a put's rise and slide, the way back) is held by members of its crew's activity. Some carry it
//! from the start: each has its own grip. Others are apart from the crew (#5434: a stay, on another level) and hold
//! nothing at the start. The way is judged whole, one tick at a time, before anything moves, and the result is a
//! plain list: who holds which grip from which tick to which.
//!
//! - A carrier holds its own grip from the first tick for as long as it reaches it without a break. Once it has let
//!   go it does not take hold again on this way.
//! - One apart takes, at the first tick it reaches a grip nobody holds, the free grip nearest its feet (ties: the
//!   grip's order in the entry), and keeps it while it reaches it. One take per way.
//! - Reach is one function for both ([`out_of_reach`]): each member's feet in the crew's ground's frame, height
//!   included, so a hold half a metre under the feet is out of reach as one above the standing reach is.
//! - The way is admitted when at every tick the holders number at least the load's crew, or the load bears on a
//!   support there and at least one holds. Else `part.unheld`: where the load is, how many hold of how many, who lost
//!   its hold and why.
//!
//! Nothing here names a kind or a role, moves a body or reads a tree: the caller gives where the load's node is at
//! each tick, where each member's feet are then, and whether the load bears there.

use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::world_model::show;

use crate::assembly::{Carrier, out_of_reach};

type R<T> = Result<T, Refusal>;

/// The way's refusal: at some tick too few hold the load.
pub const UNHELD: &str = "part.unheld";
const NEXT: &str = "; next: more members where they reach it on the way, on the level it leaves or the one it comes to";

/// A member of the load's activity on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub body: Id,
    /// Its standing reach above its feet, µm (`i64::MIN`: it stands on no floor and reaches nothing).
    pub reach: i64,
    /// A carrier's own hold as the way starts, in the node's frame, µm; None for one apart from the crew.
    pub grip: Option<Vec3>,
    /// A carrier's two hands there, when its grip's entry authors them.
    pub hands: Option<[Vec3; 2]>,
}

/// A member apart from the crew, where it stands as the way starts: its feet in the crew's ground's frame, µm, and
/// its standing reach above them ([`Member::reach`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    pub body: Id,
    pub feet: Vec3,
    pub reach: i64,
}

/// One member's hold on the way: `grip` (the node's frame, µm) from tick `from` until tick `until`, the first tick
/// it holds no more (None: to the way's end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub body: Id,
    pub grip: Vec3,
    pub from: usize,
    pub until: Option<usize>,
}

impl Hold {
    /// Whether it holds at tick `k`.
    pub fn at(&self, k: usize) -> bool {
        self.from <= k && self.until.is_none_or(|u| k < u)
    }
}

/// A way, as its caller reads it: ticks `0..=last`.
pub struct Way<'a> {
    pub last: usize,
    /// How many hold the load when it bears on nothing.
    pub crew: usize,
    /// The load's grips in the node's frame, µm, in its entry's order: what one apart may take.
    pub grips: &'a [Vec3],
    /// The node's pose at a tick, in the crew's ground's frame.
    pub node: &'a dyn Fn(usize) -> R<(Vec3, Quat)>,
    /// Where a member's feet are at a tick, in the same frame (one that is walked beside the load moves).
    pub feet: &'a dyn Fn(Id, usize) -> Vec3,
    /// Whether the load, its node as at a tick, rests on a support.
    pub bears: &'a dyn Fn(usize) -> bool,
}

/// Why `m`, its feet at `feet`, does not reach `hold` (a grip and its authored hands) with the node at `node`, if it
/// does not.
fn unreached(
    m: &Member,
    feet: Vec3,
    hold: (Vec3, Option<[Vec3; 2]>),
    node: (Vec3, Quat),
) -> Option<Refusal> {
    let c = Carrier {
        body: m.body,
        feet,
        reach: m.reach,
        grip: hold.0,
        hands: hold.1,
    };
    out_of_reach(&[c], node).err()
}

/// Who holds the load at every tick of `way` (the module's rule): each hold in the order it begins, or `part.unheld`
/// at the first tick too few hold it.
pub fn held(members: &[Member], way: &Way) -> R<Vec<Hold>> {
    let mut holds: Vec<Hold> = Vec::new();
    // Each member's hold now (an index into `holds`), and whether it has held or tried its own grip on this way.
    let mut now: Vec<Option<usize>> = vec![None; members.len()];
    let mut had = vec![false; members.len()];
    // The last who let go, and why: the refusal names it.
    let mut lost: Option<(Id, String)> = None;
    for k in 0..=way.last {
        let node = (way.node)(k)?;
        // Those who hold and reach no more let go.
        for (i, m) in members.iter().enumerate() {
            let Some(h) = now[i] else { continue };
            let grip = holds[h].grip;
            let hands = m.hands.filter(|_| m.grip == Some(grip));
            let feet = (way.feet)(m.body, k);
            if let Some(why) = unreached(m, feet, (grip, hands), node) {
                holds[h].until = Some(k);
                now[i] = None;
                lost = Some((m.body, why.detail));
            }
        }
        // A carrier holds its own grip from the start. One apart takes the free grip nearest its feet that it reaches.
        for (i, m) in members.iter().enumerate() {
            if had[i] {
                continue;
            }
            let feet = (way.feet)(m.body, k);
            let took = match m.grip {
                Some(grip) => {
                    had[i] = true;
                    match unreached(m, feet, (grip, m.hands), node) {
                        None => Some(grip),
                        Some(why) => {
                            lost = Some((m.body, why.detail));
                            None
                        }
                    }
                }
                None => {
                    let mut best: Option<(i128, Vec3)> = None;
                    for g in way.grips {
                        if holds.iter().any(|h| h.at(k) && h.grip == *g)
                            || unreached(m, feet, (*g, None), node).is_some()
                        {
                            continue;
                        }
                        let at = node.1.rotate(*g).map_err(|e| Refusal {
                            name: "part-pose",
                            detail: format!("{e:?}"),
                        })?;
                        let (dx, dz) = (
                            i128::from(node.0.x + at.x - feet.x),
                            i128::from(node.0.z + at.z - feet.z),
                        );
                        let far = dx * dx + dz * dz;
                        if best.is_none_or(|b| far < b.0) {
                            best = Some((far, *g));
                        }
                    }
                    best.map(|b| b.1)
                }
            };
            if let Some(grip) = took {
                had[i] = true;
                now[i] = Some(holds.len());
                holds.push(Hold {
                    body: m.body,
                    grip,
                    from: k,
                    until: None,
                });
            }
        }
        let n = now.iter().flatten().count();
        if n >= way.crew || (n >= 1 && (way.bears)(k)) {
            continue;
        }
        // What to do next is said once: by the one who let go, where its reach says it.
        let why = match &lost {
            Some((body, why)) if why.contains("next:") => {
                format!("; {} let go: {why}", show(*body))
            }
            Some((body, why)) => format!("; {} let go: {why}{NEXT}", show(*body)),
            None => NEXT.to_owned(),
        };
        return Err(Refusal {
            name: UNHELD,
            detail: format!(
                "with the load at ({}, {}, {}) mm, {n} of the {} it needs would hold it{}{why}",
                node.0.x / 1000,
                node.0.y / 1000,
                node.0.z / 1000,
                way.crew,
                if n == 0 {
                    ""
                } else {
                    ", resting on nothing there"
                }
            ),
        });
    }
    Ok(holds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    const MM: i64 = 1_000;
    /// A carrier's standing reach in these tables, µm.
    const REACH: i64 = 2_060 * MM;

    fn id(n: u64) -> Id {
        Id::new(Scope([0x31; 16]), n).unwrap()
    }

    /// Each hold of a table: the member, the height of the grips where it begins and where it ends, mm.
    type Table = Vec<(u64, i64, Option<i64>)>;

    /// A crate 1000 by 400 by 400 mm with four grips 200 mm up, one at each corner of its long sides, raised straight
    /// up beside the edge of a floor `floor` µm above the ground, 10 mm a tick, from its grips at 1.05 m to 0.2 m
    /// over that floor. Two carry it on the ground (members 1 and 2, on its far side from the floor); `stays` stand
    /// on the floor, 0.34 m back from its edge (members 3 and 4).
    fn raised(floor: i64, stays: u64, bears: bool) -> Result<Table, Refusal> {
        let grip = |x: i64, z: i64| Vec3::new(x * MM, 200 * MM, z * MM);
        let grips = [
            grip(-500, -200),
            grip(500, -200),
            grip(-500, 200),
            grip(500, 200),
        ];
        let member = |n: u64, grip: Option<Vec3>| Member {
            body: id(n),
            reach: REACH,
            grip,
            hands: None,
        };
        let mut members = vec![member(1, Some(grips[0])), member(2, Some(grips[1]))];
        members.extend((0..stays).map(|n| member(3 + n, None)));
        // The floor's edge 100 mm from the crate's near face; the stays 340 mm back from it.
        let who: Vec<Id> = members.iter().map(|m| m.body).collect();
        let feet = move |body: Id, _: usize| match who.iter().position(|b| *b == body) {
            Some(0) => Vec3::new(-500 * MM, 0, -600 * MM),
            Some(1) => Vec3::new(500 * MM, 0, -600 * MM),
            Some(2) => Vec3::new(-500 * MM, floor, 640 * MM),
            _ => Vec3::new(500 * MM, floor, 640 * MM),
        };
        let height = |k: usize| 1_050 * MM + k as i64 * 10 * MM;
        let last = usize::try_from((floor + 200 * MM - 1_050 * MM) / (10 * MM)).unwrap();
        let node = move |k: usize| Ok((Vec3::new(0, height(k) - 200 * MM, 0), Quat::IDENTITY));
        let way = Way {
            last,
            crew: 2,
            grips: &grips,
            node: &node,
            feet: &feet,
            bears: &|_| bears,
        };
        let n = |body: Id| 1 + members.iter().position(|m| m.body == body).unwrap() as u64;
        held(&members, &way).map(|holds| {
            holds
                .iter()
                .map(|h| {
                    (
                        n(h.body),
                        height(h.from) / MM,
                        h.until.map(|u| height(u) / MM),
                    )
                })
                .collect()
        })
    }

    /// #9131, the table of a hand-up. Two below and two stays 0.34 m back from the edge of a floor 2.4 m up: the two
    /// below hold from the start until their grips pass their standing reach (2.06 m: the first tick without them
    /// is 2.07 m); each stay takes the free grip on its side once it is less than 0.5 m under its feet (the first
    /// tick over 1.9 m is 1.91 m) and holds it to the end. All four hold from 1.91 m to 2.06 m, then the two stays.
    /// Main has no such way: a feed's carriers must each reach through its whole first leg, and nobody above takes over.
    #[test]
    fn two_below_hand_a_crate_up_to_two_stays_on_a_floor_2_4_m_up() {
        let holds = raised(2_400 * MM, 2, false).expect("held all the way");
        println!("{holds:?}");
        assert_eq!(
            holds,
            vec![
                (1, 1_050, Some(2_070)),
                (2, 1_050, Some(2_070)),
                (3, 1_910, None),
                (4, 1_910, None),
            ]
        );
    }

    /// The same floor at 2.6 m: the stays reach a grip only over 2.1 m, the two below only to 2.06 m. Between them
    /// nobody holds, so the way is refused `part.unheld` before anything moves, naming where the load is, how many
    /// hold of how many, and who let go and why.
    #[test]
    fn a_floor_2_6_m_up_is_out_of_the_reach_of_both_levels_at_once() {
        let r = raised(2_600 * MM, 2, false).expect_err("nobody holds from 2.07 m to 2.1 m");
        println!("{r}");
        assert_eq!(r.name, UNHELD);
        assert!(r.detail.contains("0 of the 2"), "{}", r.detail);
        assert!(r.detail.contains("let go"), "{}", r.detail);
        assert!(r.detail.contains("(0, 1870, 0) mm"), "{}", r.detail);
    }

    /// With one stay at 2.4 m, one holds once the two below let go: `part.unheld`, unless the load bears on a support
    /// there, when one holder is enough.
    #[test]
    fn one_stay_alone_holds_only_a_load_that_bears_on_a_support() {
        let r = raised(2_400 * MM, 1, false).expect_err("one holds of two");
        println!("{r}");
        assert_eq!(r.name, UNHELD);
        assert!(r.detail.contains("1 of the 2"), "{}", r.detail);
        let holds = raised(2_400 * MM, 1, true).expect("borne, one holds");
        assert_eq!(
            holds,
            vec![
                (1, 1_050, Some(2_070)),
                (2, 1_050, Some(2_070)),
                (3, 1_910, None),
            ]
        );
    }

    /// #9131: a feed judges its holds by this rule. The same crate, raised from its carriers' hands (grips at 1.05 m)
    /// to a floor 2.4 m up and slid 0.6 m onto it. With two stays on that floor the feed is admitted: both carriers
    /// let go on the first leg, before the slide starts, each stay takes a grip before they do and keeps it to the
    /// end, and nobody is stepped aside. With no stay it is refused `part.unheld`. On main the first is refused: every
    /// carrier had to reach through the whole first leg.
    #[test]
    fn a_feed_hands_its_part_up_to_the_members_apart_on_the_floor_it_comes_to() {
        use crate::assembly::{Carrier, Feed, fed};
        let floor = 2_400 * MM;
        let grip = |x: i64, z: i64| Vec3::new(x * MM, 200 * MM, z * MM);
        let grips = [
            grip(-500, -200),
            grip(500, -200),
            grip(-500, 200),
            grip(500, 200),
        ];
        let carrier = |n: u64, x: i64, grip: Vec3| Carrier {
            body: id(n),
            feet: Vec3::new(x * MM, 0, -600 * MM),
            reach: REACH,
            grip,
            hands: None,
        };
        let carriers = [carrier(1, -500, grips[0]), carrier(2, 500, grips[1])];
        let stay = |n: u64, x: i64| Stands {
            body: id(n),
            feet: Vec3::new(x * MM, floor, 640 * MM),
            reach: REACH,
        };
        let stays = [stay(3, -500), stay(4, 500)];
        let from = (Vec3::new(0, 850 * MM, 0), Quat::IDENTITY);
        let to = (Vec3::new(0, floor, 600 * MM), Quat::IDENTITY);
        let feed = |apart| Feed::<()> {
            most: 5_000 * MM,
            half_length: 500 * MM,
            place: 0,
            clear: &|_, _, _| Ok(()),
            straight: &|_, _, _| Ok(()),
            planned: &|_, _, _, _| None,
            meets: &|_, _, _| false,
            bears: &|_, _| false,
            walk: &|_, _, _, _| false,
            radius: &|_| 300,
            apart,
            grips: &grips,
        };
        let f = fed(&(), &carriers, from, to, &feed(&stays)).expect("handed up");
        println!("{f:?}");
        assert!(f.rise > 0 && f.slide > 0);
        assert_eq!(
            f.lets.iter().map(|l| l.0).collect::<Vec<_>>(),
            vec![id(1), id(2)]
        );
        assert!(
            f.lets.iter().all(|l| l.1 < 0),
            "both let go on the first leg"
        );
        assert_eq!(
            f.takes.iter().map(|t| (t.0, t.1, t.3)).collect::<Vec<_>>(),
            vec![(id(3), grips[2], None), (id(4), grips[3], None)]
        );
        let first_let = f.lets.iter().map(|l| l.1).min().unwrap();
        assert!(
            f.takes.iter().all(|t| t.2 < first_let),
            "each stay holds before a carrier lets go"
        );
        assert!(f.walks.is_empty() && f.asides.is_empty());
        let r = fed(&(), &carriers, from, to, &feed(&[])).expect_err("nobody above");
        println!("{r}");
        assert_eq!(r.name, UNHELD);
    }

    /// With no stay the two below hold while they reach: a way that ends within their reach is admitted as ever, one
    /// that rises past it is not.
    #[test]
    fn a_crew_alone_holds_as_far_as_it_reaches() {
        assert_eq!(
            raised(1_800 * MM, 0, false).expect("within reach"),
            vec![(1, 1_050, None), (2, 1_050, None)]
        );
        assert_eq!(
            raised(2_400 * MM, 0, false).map_err(|r| r.name),
            Err(UNHELD)
        );
    }
}
