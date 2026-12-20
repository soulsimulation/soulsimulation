//! #8875: two who meet head-on on open floor by links taken in turns pass each other with room, where there is room
//! beside them. Both walk along a wall: one to a link taken in turns whose near end lies up a passage off that wall (a
//! flight's foot round a corner of its landing), the other the other way, past the passage's mouth, to a link of its
//! own along the wall (two flights from a landing) or along the floor (a narrow door with open floor beside it). They
//! meet just short of the mouth, so the first one's next corner is the mouth's, a few tenths of a metre ahead.
//! Nobody comes nearer another than the walk's guard keeps two walkers (both radii and slack), and each gets past the
//! other.
//!
//! Before: a walker on its way to wait its turn took only a way round that closed on its next corner, and beside a body
//! met just short of that corner there is none; with none, the higher id gave way where it stood, and the other passed
//! it one radius and slack off.
//!
//! The host is a fake, as `give_way`'s: a band of floor 2.2 m across with a passage 1 m wide off one edge, whose mover
//! refuses any step that would leave the floor for a body's centre and slides none; links that let nobody in.

use std::collections::BTreeMap;

use replica::effects::{Change, Event, Refusal};
use replica::encode::{Name, Value};
use replica::host::{Answer, Ask, F_TURNS, Host, Near, Seen, Skill};
use replica::ids::{Id, Scope};
use replica::pose::{ControllerInput, Vec3};
use replica::time::Micros;
use skills::route::{Leg, ROOM, Route, SLACK};

const TICK: Micros = 50_000;
const SPEED: i64 = 1_400_000;
/// Half the band's width for a body's centre, µm: a floor 2.2 m across, less a radius each side. The wall is its +z
/// edge.
const HALF: i64 = 1_100_000 - ROOM;
/// Half the passage's width for a body's centre, µm: a passage 1 m wide off the wall at x = 0, running +z.
const PASSAGE: i64 = 500_000 - ROOM;
/// How far up the passage the link's near end lies, µm: past the queue's reach from the mouth.
const UP: i64 = 1_500_000;
/// What the guard keeps between two walkers, a millimetre off for its rounding.
const KEPT: i64 = 2 * ROOM + SLACK - 1_000;

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).expect("an id")
}

#[derive(Clone)]
struct Was {
    at: Vec3,
    velocity: Vec3,
    fields: BTreeMap<u64, Value>,
}

/// One body's view of the band for one tick: itself now, the others as they were, and the links' fields.
struct Band<'a> {
    body: Id,
    now: Micros,
    was: &'a BTreeMap<Id, Was>,
    links: &'a BTreeMap<Id, BTreeMap<u64, Value>>,
    input: Option<ControllerInput>,
    set: Vec<(u64, Value)>,
}

impl Host for Band<'_> {
    fn now(&self) -> Micros {
        self.now
    }
    fn body(&self) -> Id {
        self.body
    }
    fn read(&self, node: Id) -> Option<Seen> {
        if let Some(fields) = self.links.get(&node) {
            return Some(Seen {
                id: node,
                kind: Name::new("souls:link").expect("a name"),
                parent: None,
                position: Vec3::ZERO,
                fields: fields.clone(),
            });
        }
        let w = self.was.get(&node)?;
        Some(Seen {
            id: node,
            kind: Name::new("souls:body").expect("a name"),
            parent: None,
            position: w.at,
            fields: w.fields.clone(),
        })
    }
    fn ask(&self, q: &Ask) -> Option<Answer> {
        match q {
            // A point on the floor is walked to straight, but one up the passage from outside its mouth only by the
            // mouth's near corner; one off the floor, by the nearest point on the band.
            Ask::Toward { to, .. } => {
                let from = self.was[&self.body].at;
                Some(Answer::Point(if !on_floor(*to) {
                    Vec3::new(to.x, to.y, to.z.clamp(-HALF, HALF))
                } else if to.z > HALF && from.x.abs() > PASSAGE {
                    Vec3::new(from.x.clamp(-PASSAGE, PASSAGE), to.y, HALF)
                } else {
                    *to
                }))
            }
            Ask::Near { radius } => {
                let me = self.was[&self.body].at;
                Some(Answer::Near(
                    self.was
                        .iter()
                        .filter(|(i, w)| {
                            **i != self.body
                                && (w.at.x - me.x).abs() <= *radius
                                && (w.at.z - me.z).abs() <= *radius
                        })
                        .map(|(i, w)| Near {
                            id: *i,
                            position: w.at,
                            velocity: w.velocity,
                        })
                        .collect(),
                ))
            }
            Ask::Distance { .. } => None,
        }
    }
    fn set_timer(&mut self, _after: Micros, _name: Name) -> Id {
        self.body
    }
    fn clear_timer(&mut self, _timer: Id) {}
    fn draw(&mut self) -> u64 {
        4
    }
    fn control(&mut self, input: ControllerInput) {
        self.input = Some(input);
    }
    fn cross(&mut self, _link: Id, _speed: i64) {}
    fn emit(&mut self, changes: Vec<Change>, _meaning: Option<Event>) -> Result<(), Refusal> {
        for c in changes {
            if let Change::Set { field, to, .. } = c {
                self.set.push((field, to));
            }
        }
        Ok(())
    }
}

/// Whether a body's centre may stand at `at`: on the band, or in the passage.
fn on_floor(at: Vec3) -> bool {
    at.z.abs() <= HALF || (at.z > 0 && at.x.abs() <= PASSAGE && at.z <= HALF + 2 * UP)
}

fn apart(a: Vec3, b: Vec3) -> i64 {
    let (x, z) = (i128::from(a.x - b.x), i128::from(a.z - b.z));
    (x * x + z * z).isqrt() as i64
}

/// Two walkers along the wall, facing: id 2 starts `from` µm short of the passage's mouth and walks to a link taken in
/// turns up the passage, and id 1 starts `to` µm past the mouth's middle and walks the other way, to a link of its own
/// along the wall when `both`, else along the floor. Returns the nearest the two came, the tick both were past each
/// other (id 1 past the mouth, id 2 in the passage), if they were, and the tick id 2 first named id 1 as given way to,
/// if it did.
fn meet(both: bool, from: i64, to: i64) -> (i64, Option<i64>, Option<i64>) {
    let (one, two) = (id(1), id(2));
    let (up, down) = (id(98), id(99));
    let turns = BTreeMap::from([(F_TURNS, Value::Uint(1))]);
    let links = BTreeMap::from([(up, turns.clone()), (down, turns)]);
    let mut was: BTreeMap<Id, Was> = [
        (one, Vec3::new(to, 0, HALF)),
        (two, Vec3::new(-PASSAGE - from, 0, HALF)),
    ]
    .into_iter()
    .map(|(i, at)| {
        (
            i,
            Was {
                at,
                velocity: Vec3::ZERO,
                fields: BTreeMap::new(),
            },
        )
    })
    .collect();
    let far = Vec3::new(0, 0, HALF + UP);
    let back = Vec3::new(-4_000_000, 0, HALF);
    let mut runs = BTreeMap::from([
        (
            two,
            Route::new(
                vec![
                    Leg {
                        to: far,
                        link: Some(up),
                    },
                    Leg {
                        to: Vec3::new(0, 0, HALF + 2 * UP),
                        link: None,
                    },
                ],
                SPEED,
                TICK,
            ),
        ),
        (
            one,
            Route::new(
                if both {
                    vec![
                        Leg {
                            to: back,
                            link: Some(down),
                        },
                        Leg {
                            to: Vec3::new(back.x - 4_000_000, 0, HALF),
                            link: None,
                        },
                    ]
                } else {
                    vec![Leg {
                        to: Vec3::new(back.x - 4_000_000, 0, HALF),
                        link: None,
                    }]
                },
                SPEED,
                TICK,
            ),
        ),
    ]);
    let (mut nearest, mut past, mut gave, mut now) = (i64::MAX, None, None, 0);
    for tick in 0..400i64 {
        let mut next = was.clone();
        for (body, run) in runs.iter_mut() {
            let mut host = Band {
                body: *body,
                now,
                was: &was,
                links: &links,
                input: None,
                set: Vec::new(),
            };
            run.step(&mut host);
            let me = next.get_mut(body).expect("a body");
            for (f, to) in host.set {
                me.fields.insert(f, to);
            }
            let v = host.input.map_or(Vec3::ZERO, |i| i.velocity);
            let at = Vec3::new(
                me.at.x + v.x * TICK / 1_000_000,
                0,
                me.at.z + v.z * TICK / 1_000_000,
            );
            if on_floor(at) && at != me.at {
                (me.at, me.velocity) = (at, v);
            } else {
                me.velocity = Vec3::ZERO;
            }
        }
        was = next;
        now += TICK;
        nearest = nearest.min(apart(was[&one].at, was[&two].at));
        if past.is_none() && was[&one].at.x < -PASSAGE - KEPT && was[&two].at.z > HALF {
            past = Some(tick);
        }
        if gave.is_none()
            && was[&two]
                .fields
                .get(&replica::host::F_GIVES_WAY)
                .and_then(|v| replica::effects::read_id(v).ok())
                == Some(one)
        {
            gave = Some(tick);
        }
    }
    (nearest, past, gave)
}

/// Where id 2 starts short of the mouth and id 1 past it, µm: they meet from about one to four tenths of a metre short
/// of the mouth's corner, at three speeds of coming together.
const STARTS: [(i64, i64); 9] = [
    (1_000_000, 200_000),
    (1_000_000, 400_000),
    (1_000_000, 600_000),
    (1_600_000, 800_000),
    (1_600_000, 1_000_000),
    (1_600_000, 1_200_000),
    (2_200_000, 1_400_000),
    (2_200_000, 1_600_000),
    (2_200_000, 1_800_000),
];

/// Two on a landing, each on its way to a flight of its own, one round the corner of the passage: each passes the other
/// with the guard's room, wherever short of the corner they meet.
#[test]
fn c8875_two_on_their_way_to_links_taken_in_turns_pass_each_other_with_room_on_open_floor() {
    for (from, to) in STARTS {
        let (nearest, past, gave) = meet(true, from, to);
        println!("#8875 landing, {from}/{to}: nearest {nearest} µm, past at tick {past:?}, gave way at {gave:?}");
        assert!(nearest >= KEPT, "{from}/{to}: nearest {nearest} µm, under {KEPT}");
        assert!(past.is_some(), "{from}/{to}: the two get past each other");
    }
}

/// One walks to a narrow door up the passage, and one comes along the floor past its mouth: they pass with the guard's
/// room.
#[test]
fn c8875_at_a_narrow_door_with_floor_beside_it_two_pass_with_room() {
    for (from, to) in STARTS {
        let (nearest, past, gave) = meet(false, from, to);
        println!("#8875 door, {from}/{to}: nearest {nearest} µm, past at tick {past:?}, gave way at {gave:?}");
        assert!(nearest >= KEPT, "{from}/{to}: nearest {nearest} µm, under {KEPT}");
        assert!(past.is_some(), "{from}/{to}: the two get past each other");
    }
}
