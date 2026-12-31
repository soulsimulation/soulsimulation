//! How fast a Soul goes on a walk, answered by a rule of the world's own (#11543). It is asked once, as an act with a walk
//! in it starts ([`crate::bodies::Bodies::ask_pace`]), with what the world has then, and answers 0, the world's own pace, or
//! that pace in per cent, [`LEAST`] to [`MOST`]. That holds to the end of the act's walk. Whatever goes wrong with an
//! answer, the walk goes at the world's own pace, and the host is told ([`Own::failed`]).

use std::collections::BTreeMap;

use replica::hatch::Loaded;
use replica::ids::Id;
use replica::rules::json::Value as Json;
use replica::sky::{self, Calendar, DAY_US, Sky};
use replica::time::Micros;
use replica::tree::Tree;
use sim::gaits;
use sim::slots::hands::{Hand, in_slot};

use super::{Own, R, day_of, guarded};

/// The least and the most a rule may answer, per cent of the world's own pace.
pub const LEAST: i64 = 50;
pub const MOST: i64 = 200;
/// The most steps a rule may take for one walk: many Souls may set out in one tick.
pub const STEPS_MOST: u64 = 20_000;
/// The gaits as a rule is told them, from 1.
const GAITS: [gaits::Gait; 3] = [gaits::WALK, gaits::JOG, gaits::RUN];
/// The weathers as a test beside a rule names them, in the order of their numbers ([`sim::daylight::place_of`]).
const WEATHERS: [&str; 7] = ["clear", "cloudy", "rain", "wind", "fog", "storm", "snow"];

/// What a rule is told of a walk that starts: its gait, 1 a walk, 2 a jog, 3 a run, and who starts it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub gait: i64,
    pub soul: Soul,
}

/// What a rule is told of a Soul that starts something, in whole numbers. A world without a time of its own (no sky) has 0
/// for the day's, the minute's and the weather's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Soul {
    /// The local day's number since 1 Jan 1970, its weekday (1 Monday to 7 Sunday) and its year, month and day.
    pub day: i64,
    pub weekday: i64,
    pub date: [i64; 3],
    /// The minutes since local midnight, 0 to 1439.
    pub minute: i64,
    /// The weather now: 0 clear, 1 cloudy, 2 rain, 3 wind, 4 fog, 5 storm, 6 snow.
    pub weather: i64,
    /// Where the body stands, mm along the world's x, y (up) and z.
    pub at: [i64; 3],
    /// How many things its hands hold.
    pub hands: i64,
    /// The number of its body, the last part of its id.
    pub body: i64,
    pub seed: i64,
}

impl Soul {
    /// `first`, then its own words, in the order a rule reads them.
    pub(super) fn words(&self, first: i64) -> Vec<i64> {
        let [year, month, day] = self.date;
        let [x, y, z] = self.at;
        vec![
            first,
            self.day,
            self.weekday,
            year,
            month,
            day,
            self.minute,
            self.weather,
            x,
            y,
            z,
            self.hands,
            self.body,
            self.seed,
        ]
    }
}

/// What a rule is told of a walk at `gait` that `body` starts at `now`, as `tree` has the world; `hands` are its family's.
pub(crate) fn asked(
    tree: &Tree,
    body: Id,
    hands: &[Hand],
    gait: Option<&str>,
    now: Micros,
) -> Asked {
    let gait = GAITS.iter().position(|g| Some(g.name) == gait).unwrap_or(0);
    Asked {
        gait: gait as i64 + 1,
        soul: soul(tree, body, hands, now),
    }
}

/// What a rule is told of `body`, whose hands are `hands`, at `now`, as `tree` has the world.
pub(crate) fn soul(tree: &Tree, body: Id, hands: &[Hand], now: Micros) -> Soul {
    let root = tree.node(tree.root());
    let fields = root.as_ref().map(|r| r.fields());
    let local = (fields.and_then(Calendar::read)).and_then(|cal| cal.local(now).ok());
    let day = local.map_or(0, |l| l.div_euclid(DAY_US));
    let (date, weekday) = local.map_or(([0; 3], 0), |_| sky::civil_from_days(day));
    let weather = (fields.and_then(Sky::read))
        .and_then(|s| sim::daylight::place_of(s.weather.as_str()))
        .unwrap_or(0);
    let mm = |um: i64| um.div_euclid(1000);
    let at = crate::acts::world_when(tree, body, Some(now));
    let held = hands
        .iter()
        .filter(|h| in_slot(tree, body, h.slot).is_some());
    Soul {
        day,
        weekday,
        date,
        minute: local.map_or(0, |l| l.rem_euclid(DAY_US) / 60_000_000),
        weather: weather as i64,
        at: at.map_or([0; 3], |p| [p.x, p.y, p.z].map(mm)),
        hands: held.count() as i64,
        body: i64::try_from(body.counter()).unwrap_or(0),
        seed: (fields.and_then(|f| f.get(&sky::F_SEED)))
            .and_then(sky::as_int)
            .unwrap_or(0),
    }
}

/// `per_cent` of a pace of the world's, µm a second, within what any walk may have ([`gaits::WALK_LEAST`], the engine's
/// own run).
pub(crate) fn at(own: i64, per_cent: i64) -> i64 {
    (own * per_cent / 100).clamp(gaits::WALK_LEAST, gaits::RUN.speed)
}

/// One walk asked of `module`: the per cent it answers, or none for the world's own pace, and the steps it took.
pub(super) fn answer(module: &Loaded, asked: &Asked) -> R<(Option<i64>, u64)> {
    let ran = guarded(|| module.run(&[asked.soul.words(asked.gait)], STEPS_MOST))?;
    match ran.answer {
        0 => Ok((None, ran.steps)),
        p if (LEAST..=MOST).contains(&p) => Ok((Some(p), ran.steps)),
        p => Err(format!(
            "addon-answer-malformed: a pace is 0, or {LEAST} to {MOST} per cent of the world's own, not {p}"
        )),
    }
}

impl Own {
    /// The pace of the walk `asked`, in per cent of the world's own, or none for that itself: the rule's word, or its
    /// failure.
    pub(crate) fn per_cent(&self, asked: &Asked) -> Option<i64> {
        self.said(|module| answer(module, asked).map(|(p, _)| p))
    }
}

/// What a rule said for the acts under way, by body and act, in per cent of the world's own pace.
#[derive(Default)]
pub(crate) struct Said(BTreeMap<Id, Vec<(Id, i64)>>);

impl Said {
    /// It said `per_cent`, or nothing, for the act `id` that `body` starts. What it said for the act the body is on,
    /// `live`, stays, as the new one may yet be refused; older ones go.
    pub(crate) fn keep(&mut self, (id, body): (Id, Id), per_cent: Option<i64>, live: Option<Id>) {
        let said = self.0.entry(body).or_default();
        said.retain(|(of, _)| *of != id && Some(*of) == live);
        said.extend(per_cent.map(|p| (id, p)));
        if said.is_empty() {
            self.0.remove(&body);
        }
    }

    pub(crate) fn of(&self, (id, body): (Id, Id)) -> Option<i64> {
        let said = self.0.get(&body)?;
        said.iter().find(|(of, _)| *of == id).map(|(_, p)| *p)
    }
}

/// The walks a rule is tried with before it is taken: each gait by each of [`souls`].
pub(super) fn tried() -> impl Iterator<Item = Asked> {
    (1..).zip(souls()).map(|(i, soul)| Asked {
        gait: (i - 1) % 3 + 1,
        soul,
    })
}

/// The Souls a rule is tried with, three in each weather and at each hour of the day, over a year from 1 Jan 2027, here and
/// there, with free hands and with full ones.
pub(super) fn souls() -> impl Iterator<Item = Soul> {
    (0..3 * 6 * 24).map(|i: i64| {
        let day = 20_819 + i * 365 / 432;
        let (date, weekday) = sky::civil_from_days(day);
        Soul {
            day,
            weekday,
            date,
            minute: (i / 18) * 60 + i % 60,
            weather: i / 3 % 6,
            at: [(i % 7 - 3) * 40_000, i % 5 * 500, (i % 11 - 5) * 40_000],
            hands: (i + i / 3) % 3,
            body: i % 13,
            seed: super::SEED_TRIED as i64,
        }
    })
}

/// A walk of a rule's own test, `{"gait": "jog", "day": "2027-03-04", "time": "18:30", "weather": "rain", "x": 0, "y": 0,
/// "z": 0, "hands": 0, "body": 0, "pace": 150}`, and the per cent it expects, `null` for the world's own pace. What it leaves
/// out is a walk at noon on 1 Jan 2027 in clear weather, from the middle of the world with free hands; `x`, `y` and `z` are
/// metres.
pub(super) fn case(of: &Json) -> R<(Asked, Option<i64>)> {
    let (mut gait, mut soul, mut pace) = (1, noon(), None);
    for (k, v) in of.obj().ok_or("a walk is an object")? {
        match k.as_str() {
            "gait" => gait = named(k, v, &GAITS.map(|g| g.name))? + 1,
            "pace" => {
                pace = Some(match v {
                    Json::Null => None,
                    v => Some(whole(k, v)?),
                })
            }
            k if soul.told(k, v)? => {}
            k => return Err(format!("a walk has no \"{k}\"")),
        }
    }
    let pace = pace.ok_or("a walk says the \"pace\" it expects, per cent or null")?;
    Ok((Asked { gait, soul }, pace))
}

/// `v`, a whole number a test gives for `k`.
pub(super) fn whole(k: &str, v: &Json) -> R<i64> {
    match v {
        Json::Int(n) => i64::try_from(*n).map_err(|_| format!("\"{k}\" is too large")),
        _ => Err(format!("\"{k}\" is a whole number")),
    }
}

/// Which of the names `of` a test gives for `k`, from 0.
fn named(k: &str, v: &Json, of: &[&str]) -> R<i64> {
    (v.str().and_then(|v| of.iter().position(|o| *o == v)))
        .map(|at| at as i64)
        .ok_or_else(|| format!("\"{k}\" is one of {}", of.join(", ")))
}

/// The Soul of a rule's own test that says nothing of it: at noon on 1 Jan 2027 in clear weather, in the middle of the world,
/// with free hands.
pub(super) fn noon() -> Soul {
    let (date, weekday) = sky::civil_from_days(20_819);
    Soul {
        day: 20_819,
        date,
        weekday,
        minute: 12 * 60,
        seed: super::SEED_TRIED as i64,
        ..Soul::default()
    }
}

impl Soul {
    /// What a rule's own test says of it under `k`; false for a `k` that is none of its.
    pub(super) fn told(&mut self, k: &str, v: &Json) -> R<bool> {
        match k {
            "day" => {
                self.day = (v.str().and_then(day_of)).ok_or("\"day\" is written 2027-03-04")?;
                (self.date, self.weekday) = sky::civil_from_days(self.day);
            }
            "time" => {
                self.minute = (v.str().and_then(minute_of)).ok_or("\"time\" is written 18:30")?
            }
            "weather" => self.weather = named(k, v, &WEATHERS)?,
            "x" => self.at[0] = whole(k, v)?.saturating_mul(1000),
            "y" => self.at[1] = whole(k, v)?.saturating_mul(1000),
            "z" => self.at[2] = whole(k, v)?.saturating_mul(1000),
            "hands" => self.hands = whole(k, v)?,
            "body" => self.body = whole(k, v)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// The minutes since midnight of `text`, a time as `18:30`.
fn minute_of(text: &str) -> Option<i64> {
    let (h, m) = text.split_once(':')?;
    let two = |t: &str| (t.len() == 2).then(|| t.parse::<u8>().ok()).flatten();
    let (h, m) = (two(h)?, two(m)?);
    (h < 24 && m < 60).then(|| i64::from(h) * 60 + i64::from(m))
}
