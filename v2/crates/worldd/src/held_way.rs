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
//!   grip's order in the entry), and keeps it while it reaches it. One take per way. It takes only a grip whose hands
//!   it has free: one whose hands are full, on a thing it holds or on another load, takes none.
//! - Reach is one function for both ([`out_of_reach`]): each member's feet in the crew's ground's frame, height
//!   included, so a hold half a metre under the feet is out of reach as one above the standing reach is.
//! - The way is admitted when at every tick the holders number at least the load's crew, or the load bears on a
//!   support there and at least one holds ([`enough`]). Else `part.unheld`: where the load is, how many hold of how
//!   many, who lost its hold and why.
//! - One who holds by the way's judgment, now or later on it, and leaves is taken off it, and the rest of the way is
//!   judged again by the same rule with the holds that are left ([`without`], #9274). Nobody takes its grip in its place.
//!
//! Nothing here names a kind or a role, moves a body or reads a tree: the caller gives where the load's node is at
//! each tick, where each member's feet are then, and whether the load bears there.

use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::world_model::show;

use crate::assembly::{Carrier, out_of_reach, reaches};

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
    /// How much farther than most it reaches ([`Carrier::more`]), µm.
    pub more: i64,
    /// A carrier's own hold as the way starts, in the node's frame, µm; None for one apart from the crew.
    pub grip: Option<Vec3>,
    /// A carrier's two hands there, when its grip's entry authors them.
    pub hands: Option<[Vec3; 2]>,
    /// The most hands a grip may need for one apart to take it ([`Stands::spare`]); a carrier's are on its own.
    pub spare: usize,
}

/// A member apart from the crew, where it stands as the way starts: its feet in the crew's ground's frame, µm, and
/// its standing reach above them ([`Member::reach`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    pub body: Id,
    pub feet: Vec3,
    pub reach: i64,
    /// How much farther than most it reaches ([`Carrier::more`]), µm.
    pub more: i64,
    /// The most hands a grip may need for it to take that grip: 2, 1, or 0 with none free.
    pub spare: usize,
}

/// A grip of the load one apart may take, in the node's frame, µm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grip {
    pub at: Vec3,
    /// Its two hands, when its entry authors them: each must reach, as a carrier's must.
    pub hands: Option<[Vec3; 2]>,
    /// The hands it needs.
    pub needs: usize,
    /// The carriers who hold it as the way starts. Their hold may lie elsewhere than `at` (a side carrier's is at the
    /// load's edge): the grip is theirs until they let go.
    pub by: Vec<Id>,
}

/// One member's hold on the way: `grip` (the node's frame, µm) from tick `from` until tick `until`, the first tick
/// it holds no more (None: to the way's end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub body: Id,
    pub grip: Vec3,
    pub hands: Option<[Vec3; 2]>,
    pub from: usize,
    pub until: Option<usize>,
}

impl Hold {
    /// Whether it holds at tick `k`.
    pub fn at(&self, k: usize) -> bool {
        self.from <= k && self.until.is_none_or(|u| k < u)
    }
}

/// Whether `n` holders are enough for a load of `crew` that `bears` on a support or does not.
pub(crate) fn enough(n: usize, crew: usize, bears: impl FnOnce() -> bool) -> bool {
    n >= crew || (n >= 1 && bears())
}

/// One member's hold on a way under way, on the world's clock: from `from` until `until`, the first time it holds no
/// more (None: to the way's end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    pub body: Id,
    pub from: Micros,
    pub until: Option<Micros>,
}

/// #9274: whether a way under way still holds with no hold of `gone` in it: at each of `times`, its ticks from now to
/// its end, the holds left are enough for `crew` ([`enough`]; `bears`: whether the load bears on a support where it is
/// then). Else the first time they are not, and how many hold there.
pub fn without(
    holds: &[Due],
    gone: Id,
    crew: usize,
    times: impl IntoIterator<Item = Micros>,
    bears: &dyn Fn(Micros) -> bool,
) -> Result<(), (Micros, usize)> {
    let there =
        |h: &&Due, t: Micros| h.body != gone && h.from <= t && h.until.is_none_or(|u| t < u);
    for t in times {
        let n = holds.iter().filter(|h| there(h, t)).count();
        if !enough(n, crew, || bears(t)) {
            return Err((t, n));
        }
    }
    Ok(())
}

/// A way, as its caller reads it: ticks `0..=last`.
pub struct Way<'a> {
    pub last: usize,
    /// How many hold the load when it bears on nothing.
    pub crew: usize,
    /// The load's grips, in its entry's order: what one apart may take.
    pub grips: &'a [Grip],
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
    out_of_reach(&[at_hold(m, feet, hold)], node).err()
}

fn at_hold(m: &Member, feet: Vec3, (grip, hands): (Vec3, Option<[Vec3; 2]>)) -> Carrier {
    Carrier {
        body: m.body,
        feet,
        more: m.more,
        reach: m.reach,
        grip,
        hands,
    }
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
    // The last one apart who reached a free grip and had not the hands for it: the refusal names it too.
    let mut full: Option<Id> = None;
    // The carriers first, whatever order they come in: a grip is free only of those who hold it already.
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by_key(|i| members[*i].grip.is_none());
    for k in 0..=way.last {
        let node = (way.node)(k)?;
        // Those who hold and reach no more let go.
        for (i, m) in members.iter().enumerate() {
            let Some(h) = now[i] else { continue };
            let (grip, hands) = (holds[h].grip, holds[h].hands);
            let feet = (way.feet)(m.body, k);
            if let Some(why) = unreached(m, feet, (grip, hands), node) {
                holds[h].until = Some(k);
                now[i] = None;
                lost = Some((m.body, why.detail));
            }
        }
        // A carrier holds its own grip from the start. One apart takes the free grip nearest its feet that it reaches.
        for i in order.iter().copied() {
            let m = &members[i];
            if had[i] {
                continue;
            }
            let feet = (way.feet)(m.body, k);
            let took = match m.grip {
                Some(grip) => {
                    had[i] = true;
                    match unreached(m, feet, (grip, m.hands), node) {
                        None => Some((grip, m.hands)),
                        Some(why) => {
                            lost = Some((m.body, why.detail));
                            None
                        }
                    }
                }
                None => {
                    let mut best: Option<(i128, &Grip)> = None;
                    for g in way.grips {
                        let theirs = |h: &Hold| h.grip == g.at || g.by.contains(&h.body);
                        // Asked of every grip at every tick of a way: why not is not written down.
                        if holds.iter().any(|h| h.at(k) && theirs(h))
                            || !reaches(&at_hold(m, feet, (g.at, g.hands)), node)
                        {
                            continue;
                        }
                        if g.needs > m.spare {
                            full = Some(m.body);
                            continue;
                        }
                        let at = node.1.rotate(g.at).map_err(|e| Refusal {
                            name: "part-pose",
                            detail: format!("{e:?}"),
                        })?;
                        let (dx, dz) = (
                            i128::from(node.0.x + at.x - feet.x),
                            i128::from(node.0.z + at.z - feet.z),
                        );
                        let far = dx * dx + dz * dz;
                        if best.is_none_or(|b| far < b.0) {
                            best = Some((far, g));
                        }
                    }
                    best.map(|b| (b.1.at, b.1.hands))
                }
            };
            if let Some((grip, hands)) = took {
                had[i] = true;
                now[i] = Some(holds.len());
                holds.push(Hold {
                    body: m.body,
                    grip,
                    hands,
                    from: k,
                    until: None,
                });
            }
        }
        let n = now.iter().flatten().count();
        if enough(n, way.crew, || (way.bears)(k)) {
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
        let full = full.map_or(String::new(), |body| {
            format!("; {} reaches a grip but its hands are full", show(body))
        });
        return Err(Refusal {
            name: UNHELD,
            detail: format!(
                "with the load at ({}, {}, {}) mm, {n} of the {} it needs would hold it{}{full}{why}",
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

    /// A grip at `at` that needs two hands and that nobody holds.
    fn free(at: Vec3) -> Grip {
        Grip {
            at,
            hands: None,
            needs: 2,
            by: Vec::new(),
        }
    }

    /// Each hold of a table: the member, the height of the grips where it begins and where it ends, mm.
    type Table = Vec<(u64, i64, Option<i64>)>;

    /// A crate 1000 by 400 by 400 mm with four grips 200 mm up, one at each corner of its long sides, raised straight
    /// up beside the edge of a floor `floor` µm above the ground, 10 mm a tick, from its grips at 1.05 m to 0.2 m
    /// over that floor. Two carry it on the ground (members 1 and 2, on its far side from the floor); `stays` stand
    /// on the floor, 0.34 m back from its edge (members 3 and 4).
    fn raised(floor: i64, stays: u64, bears: bool) -> Result<Table, Refusal> {
        raised_by(floor, &vec![2; stays as usize], bears)
    }

    /// [`raised`], each stay with the most hands a grip may need for it to take one ([`Stands::spare`]).
    fn raised_by(floor: i64, stays: &[usize], bears: bool) -> Result<Table, Refusal> {
        let grip = |x: i64, z: i64| Vec3::new(x * MM, 200 * MM, z * MM);
        let grips = [
            grip(-500, -200),
            grip(500, -200),
            grip(-500, 200),
            grip(500, 200),
        ];
        let member = |n: u64, grip: Option<Vec3>, spare: usize| Member {
            body: id(n),
            more: 0,
            reach: REACH,
            grip,
            hands: None,
            spare,
        };
        let mut members = vec![member(1, Some(grips[0]), 0), member(2, Some(grips[1]), 0)];
        members.extend((3..).zip(stays).map(|(n, spare)| member(n, None, *spare)));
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
            grips: &grips.map(free),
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

    /// One apart takes no grip its hands are not free for. The hand-up to a floor 2.4 m up, its grips needing two hands:
    /// one of the two stays has one hand free (it holds a thing), or none: only the other takes a grip, one of two
    /// holds, and the way is refused `part.unheld`, naming the one whose hands are full. Where the load bears on a
    /// support the other holds it alone, and the one with full hands is on no row.
    #[test]
    fn one_apart_whose_hands_are_full_is_no_holder() {
        for spare in [0, 1] {
            let r = raised_by(2_400 * MM, &[spare, 2], false).expect_err("one holds of two");
            println!("{r}");
            assert_eq!(r.name, UNHELD);
            assert!(r.detail.contains("1 of the 2"), "{}", r.detail);
            let full = format!("{} reaches a grip but its hands are full", show(id(3)));
            assert!(r.detail.contains(&full), "{}", r.detail);
            assert_eq!(
                raised_by(2_400 * MM, &[spare, 2], true).expect("borne, one holds"),
                vec![
                    (1, 1_050, Some(2_070)),
                    (2, 1_050, Some(2_070)),
                    (4, 1_910, None),
                ]
            );
        }
    }

    /// #9274, the hand-up again: two below hold until 1000, those above from 800 to the end at 2000, 100 apart. With
    /// three above where two are needed, one leaves at any time and the way stands. With two, one leaves and the way is
    /// refused at the first tick the two below are gone, or at once when they are gone already. Where the load bears
    /// on a support from there on, the one left is enough; with none left it is not.
    #[test]
    fn a_way_is_judged_again_without_the_one_who_left() {
        let due = |n: u64, from: Micros, until: Option<Micros>| Due {
            body: id(n),
            from,
            until,
        };
        let below = [due(1, 0, Some(1_000)), due(2, 0, Some(1_000))];
        let above = |n: u64| (3..3 + n).map(|n| due(n, 800, None));
        let way = |stays: u64, gone: u64, now: Micros, borne: bool| {
            let holds: Vec<Due> = below.into_iter().chain(above(stays)).collect();
            let times = (now..=2_000).step_by(100);
            without(&holds, id(gone), 2, times, &|t| borne && t >= 1_000)
        };
        for now in [500, 900, 1_500] {
            assert_eq!(way(3, 5, now, false), Ok(()), "a spare one, at {now}");
            let from = now.max(1_000);
            assert_eq!(
                way(2, 4, now, false),
                Err((from, 1)),
                "a needed one, at {now}"
            );
            assert_eq!(way(2, 4, now, true), Ok(()), "borne, one holds, at {now}");
            assert_eq!(
                way(1, 3, now, true),
                Err((from, 0)),
                "borne, nobody, at {now}"
            );
        }
        // One who left and is not on the way changes nothing.
        assert_eq!(way(2, 9, 500, false), Ok(()));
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
            more: 0,
            reach: REACH,
            grip,
            hands: None,
        };
        let carriers = [carrier(1, -500, grips[0]), carrier(2, 500, grips[1])];
        let stay = |n: u64, x: i64| Stands {
            body: id(n),
            feet: Vec3::new(x * MM, floor, 640 * MM),
            more: 0,
            reach: REACH,
            spare: 2,
        };
        let stays = [stay(3, -500), stay(4, 500)];
        let from = (Vec3::new(0, 850 * MM, 0), Quat::IDENTITY);
        let to = (Vec3::new(0, floor, 600 * MM), Quat::IDENTITY);
        let loose = grips.map(free);
        let feed = |apart| Feed::<()> {
            load: None,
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
            grips: &loose,
            over: &|_, _| None,
            into: &|_, _, _, _| false,
            reads: &|_| crate::assembly::Reads {
                fixed: None,
                ground: 0,
                carriers: Vec::new(),
            },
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
        assert_eq!(r.name, "part.grip-out-of-reach");
        // One who stands there too far off to reach a grip is nobody above.
        let far = [Stands {
            feet: Vec3::new(0, floor, 3_000 * MM),
            ..stays[0]
        }];
        let r = fed(&(), &carriers, from, to, &feed(&far)).expect_err("nobody above in reach");
        assert_eq!(r.name, "part.grip-out-of-reach");
    }

    /// A load carried level past one apart, who stands on the carriers' own floor beside it: what it takes of `grips`.
    fn beside(grips: &[Grip]) -> Vec<(Id, Vec3)> {
        let carrier = |n: u64, x: i64, z: i64| Member {
            body: id(n),
            more: 0,
            reach: REACH,
            grip: Some(Vec3::new(x * MM, 0, z * MM)),
            hands: None,
            spare: 0,
        };
        // Two at the ends, one at the side, its hold at the load's edge (z 200), not on the grip's line (z 0).
        let mut members = vec![
            carrier(1, -1_000, 0),
            carrier(2, 1_000, 0),
            carrier(3, 0, 200),
        ];
        members.push(Member {
            body: id(4),
            more: 0,
            reach: REACH,
            grip: None,
            hands: None,
            spare: 2,
        });
        // The one apart comes first: carriers hold their grips before it looks for a free one, whatever the order.
        members.rotate_right(1);
        let feet = |body: Id, _: usize| match body {
            b if b == id(1) => Vec3::new(-1_400 * MM, 0, 0),
            b if b == id(2) => Vec3::new(1_400 * MM, 0, 0),
            b if b == id(3) => Vec3::new(0, 0, 500 * MM),
            _ => Vec3::new(0, 0, -500 * MM),
        };
        let way = Way {
            last: 3,
            crew: 3,
            grips,
            node: &|_| Ok((Vec3::new(0, 1_050 * MM, 0), Quat::IDENTITY)),
            feet: &feet,
            bears: &|_| false,
        };
        let holds = held(&members, &way).expect("three carry it");
        let taken = holds.iter().filter(|h| h.body == id(4));
        taken.map(|h| (h.body, h.grip)).collect()
    }

    /// A grip a carrier holds is not free, though the carrier's hold lies elsewhere than the grip: a side carrier's is
    /// at the load's edge. One apart nearest to it takes nothing while that carrier holds, and the free grip beside it
    /// where there is one.
    #[test]
    fn a_grip_a_side_carrier_holds_at_the_loads_edge_is_not_free() {
        let middle = Grip {
            by: vec![id(3)],
            ..free(Vec3::ZERO)
        };
        assert_eq!(beside(std::slice::from_ref(&middle)), vec![]);
        let next = free(Vec3::new(300 * MM, 0, 0));
        assert_eq!(beside(&[middle, next.clone()]), vec![(id(4), next.at)]);
    }

    /// One apart takes a grip whose entry authors its two hands only where each hand reaches, as a carrier does: a grip
    /// 0.5 m off its feet with one hand 0.35 m farther out is out of reach; with its hands 0.1 m either side it is not.
    #[test]
    fn each_of_a_takers_authored_hands_must_reach() {
        let pair = |a: i64, b: i64| Grip {
            hands: Some([Vec3::new(0, 0, a * MM), Vec3::new(0, 0, b * MM)]),
            ..free(Vec3::ZERO)
        };
        assert_eq!(beside(&[pair(-350, 350)]), vec![]);
        assert_eq!(beside(&[pair(-100, 100)]), vec![(id(4), Vec3::ZERO)]);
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
