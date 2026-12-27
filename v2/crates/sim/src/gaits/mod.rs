//! Gaits (Engine v2 N11a, #2735): how fast a body goes, as data. A gait is a name, a speed along the surface in µm a
//! second, and the ground it may be used on. The mover (N6) takes the speed along the surface, so a body walking up a
//! hill covers the same distance on the ground as one on the flat; the steep cells it may not stand on are cut from the
//! open ground (`crate::ground`, [`crate::ground::STEEP`]).
//!
//! Starting values are today's (walk 1.4, jog 2.5, run 4.0, wade 0.9, swim 0.8 m/s). Walk, jog and run are used on
//! dry ground; wading on ground under at most [`WADE_DEPTH`] of water, swimming on the water's surface where it is
//! deeper (N11b, #3198: the open ground's water pieces, `crate::ground::OpenGround::cut_water`).
//!
//! In a served world nobody wades or swims yet: a body goes round the water until something gives it the ability
//! (`crate::walk::town::Town::allow`, which only tests call). A change of those two speeds alone shows nothing there.
//!
//! A world may have its own three numbers for walk, jog and run ([`Paces`], #8641). They change what the three words mean
//! in that world, nothing else: which gaits there are, the ground each may use, wading and swimming stay the engine's.

use replica::effects::Refusal;

/// The ground a gait may be used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// The open ground and floors, out of the water.
    Dry,
    /// Ground under water no deeper than [`WADE_DEPTH`]: a body stands on the bed.
    Wading,
    /// A water's surface where it is deeper: a body swims at the water's level.
    Water,
}

/// The deepest water a body wades in, µm (today's 0.3 m); deeper is swimming.
pub const WADE_DEPTH: i64 = 300_000;

/// A gait: its name, its speed along the surface (µm a second) and the ground it may be used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gait {
    pub name: &'static str,
    pub speed: i64,
    pub on: &'static [Ground],
}

pub const WALK: Gait = Gait {
    name: "walk",
    speed: 1_400_000,
    on: &[Ground::Dry],
};
pub const JOG: Gait = Gait {
    name: "jog",
    speed: 2_500_000,
    on: &[Ground::Dry],
};
pub const RUN: Gait = Gait {
    name: "run",
    speed: 4_000_000,
    on: &[Ground::Dry],
};

pub const WADE: Gait = Gait {
    name: "wade",
    speed: 900_000,
    on: &[Ground::Wading],
};
pub const SWIM: Gait = Gait {
    name: "swim",
    speed: 800_000,
    on: &[Ground::Water],
};

/// Every gait on dry ground, slowest first, then wading and swimming.
pub const GAITS: [Gait; 5] = [WALK, JOG, RUN, WADE, SWIM];

impl Gait {
    /// The gait called `name`.
    pub fn named(name: &str) -> Option<Gait> {
        GAITS.into_iter().find(|g| g.name == name)
    }

    /// Whether the gait may be used on `ground`.
    pub fn allowed(&self, ground: Ground) -> bool {
        self.on.contains(&ground)
    }
}

/// The speed a walk takes for a body's manner (E10, #2781): a gait of that name gives its speed; any other word, or
/// none, walks. A manner never changes where the body may go.
pub fn speed_of(manner: Option<&str>) -> i64 {
    manner.and_then(Gait::named).unwrap_or(WALK).speed
}

/// The slowest walk a world may have, µm a second. The never-stuck ladder takes every walk for [`WALK`] and gives one up
/// that comes on less than a quarter of it (`crate::unstick`): half of [`WALK`] is twice that.
pub const WALK_LEAST: i64 = WALK.speed / 2;
/// How much faster than its walk a world's jog is at least, µm a second: a follower catches its leader up by jogging.
pub const JOG_OVER: i64 = 400_000;
/// How much faster than its world's walk a follower goes to close up, µm a second (at most [`RUN`]'s speed).
pub const CLOSING_OVER: i64 = 1_000_000;

/// How fast a walk, a jog and a run go in one world, µm a second (#8641): the engine's own by default, else what the
/// world's root names (`replica::paces::F_PACES`). Read once, at the world's start. A crew that carries a load keeps
/// the engine's own in every world: what keeps it safe is reckoned for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paces {
    walk: i64,
    jog: i64,
    run: i64,
}

impl Default for Paces {
    fn default() -> Paces {
        Paces {
            walk: WALK.speed,
            jog: JOG.speed,
            run: RUN.speed,
        }
    }
}

impl Paces {
    /// The paces `[walk, jog, run]`, mm a second, or which bound they break: a walk is at least [`WALK_LEAST`], a jog at
    /// least [`JOG_OVER`] faster, a run no slower than the jog, and nothing is faster than [`RUN`], the engine's own.
    pub fn from_mm([walk, jog, run]: [u64; 3]) -> Result<Paces, Refusal> {
        let refuse = |name, detail| Err(Refusal { name, detail });
        let um = |mm: u64| i64::try_from(mm).unwrap_or(i64::MAX).saturating_mul(1000);
        let p = Paces {
            walk: um(walk),
            jog: um(jog),
            run: um(run),
        };
        let m = |um: i64| format!("{}.{:03} m/s", um / 1_000_000, um % 1_000_000 / 1000);
        if p.walk < WALK_LEAST {
            let least = m(WALK_LEAST);
            return refuse(
                "paces.walk-slow",
                format!("a walk is at least {least}, not {}", m(p.walk)),
            );
        }
        if p.walk.max(p.jog).max(p.run) > RUN.speed {
            let most = m(RUN.speed);
            return refuse(
                "paces.too-fast",
                format!("nothing goes faster than {most}, the engine's own run"),
            );
        }
        if p.jog < p.walk + JOG_OVER {
            let least = m(p.walk + JOG_OVER);
            return refuse(
                "paces.jog-near",
                format!(
                    "with a walk of {} a jog is at least {least}, not {}: a follower catches up by jogging",
                    m(p.walk),
                    m(p.jog)
                ),
            );
        }
        if p.run < p.jog {
            return refuse(
                "paces.run-slow",
                format!(
                    "a run is no slower than a jog ({}), not {}",
                    m(p.jog),
                    m(p.run)
                ),
            );
        }
        Ok(p)
    }

    /// These paces as [`Paces::from_mm`] takes them.
    pub fn mm(&self) -> [u64; 3] {
        [self.walk, self.jog, self.run].map(|um| um.unsigned_abs() / 1000)
    }

    /// A walk's speed in this world.
    pub fn walk(&self) -> i64 {
        self.walk
    }

    /// The speed of a walk at `gait` in this world: that gait's, or a walk's when it names none.
    pub fn speed(&self, gait: Option<&str>) -> i64 {
        match gait.and_then(Gait::named) {
            Some(g) if g == JOG => self.jog,
            Some(g) if g == RUN => self.run,
            Some(g) if g != WALK => g.speed,
            _ => self.walk,
        }
    }

    /// The most a follower goes at while it closes up on a leader no faster than this, whatever its leader's pace.
    pub fn closing(&self) -> i64 {
        (self.walk + CLOSING_OVER).min(RUN.speed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worlds_own_paces_keep_their_bounds() {
        let own = Paces::default();
        assert_eq!(own.mm(), [1400, 2500, 4000]);
        assert_eq!(Paces::from_mm(own.mm()), Ok(own));
        assert_eq!(own.closing(), skills::close::FAST);
        let fast = Paces::from_mm([2800, 3200, 4000]).expect("twice as fast");
        assert_eq!((fast.walk(), fast.closing()), (2_800_000, 3_800_000));
        assert!(Paces::from_mm([700, 1100, 1100]).is_ok(), "the slowest");
        assert!(Paces::from_mm([3600, 4000, 4000]).is_ok(), "the fastest");
        for (mm, name) in [
            ([699, 2500, 4000], "paces.walk-slow"),
            ([0, 0, 0], "paces.walk-slow"),
            ([1400, 1799, 4000], "paces.jog-near"),
            ([1400, 2500, 2499], "paces.run-slow"),
            ([1400, 2500, 4001], "paces.too-fast"),
            ([4001, 4001, 4001], "paces.too-fast"),
            ([u64::MAX; 3], "paces.too-fast"),
        ] {
            assert_eq!(Paces::from_mm(mm).map_err(|e| e.name), Err(name), "{mm:?}");
        }
    }

    #[test]
    fn a_worlds_own_paces_change_the_three_words_alone() {
        let own = Paces::default();
        for g in GAITS {
            assert_eq!(own.speed(Some(g.name)), g.speed, "{}", g.name);
        }
        let fast = Paces::from_mm([2800, 3200, 4000]).expect("twice as fast");
        let speed = |g: &Gait| fast.speed(Some(g.name));
        assert_eq!(
            [&WALK, &JOG, &RUN].map(speed),
            [2_800_000, 3_200_000, 4_000_000]
        );
        assert_eq!([&WADE, &SWIM].map(speed), [WADE.speed, SWIM.speed]);
        assert_eq!(fast.speed(None), 2_800_000);
        assert_eq!(
            fast.speed(Some("stroll")),
            2_800_000,
            "a word of no gait walks"
        );
    }
}
