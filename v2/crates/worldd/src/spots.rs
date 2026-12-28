//! Where a refused edit could stand its thing instead (#11668): a spot is named only when the world would take the same edit
//! with the thing there.
//!
//! The spots are found among the things alone ([`sim::edit::Room`]): clear of every box, on the thing's own side of the
//! walls, on the same footing. An edit is judged by more than that: the stand points of free seats, the ways between them,
//! the walkers' ground, whoever stands there now. So the clock sends the same edit once more for each spot, to be checked
//! only, through every check its commit would pass, and answers the first refusal when one of them has passed, or none has.
//!
//! **Not here:** the free spot in the refusal of a Soul's set-down, which is found among the things alone.

use replica::edit::{Op, Refused};
use replica::intents::NextStep;
use replica::time::{MICROS_PER_SECOND, Micros};
use sim::edit::Room;
use sim::edit::safety::{SEARCH_TESTS, SPOT_REACH};

/// For how long after the refusal another spot is still tried: whoever sent the edit waits for the answer.
const TRIED_FOR: Micros = MICROS_PER_SECOND / 2;

/// An edit of more operations than this is refused with no spot: each try is as much work as the whole of it.
const OPS_MOST: usize = 64;

/// How much of why the nearest spot was refused is said, in bytes.
const WHY_MOST: usize = 160;

/// The refusal of a spot where the thing would shut off what is open now ([`crate::shuts`]).
const SHUTS: &str = "edit.shuts-off";

/// The spots of one refused edit, tried one after another.
pub struct Tries {
    room: Room,
    tried: usize,
    /// Why the first was refused.
    nearest: Option<String>,
    until: Micros,
    /// Why no more are tried though some are left.
    ended: Option<&'static str>,
}

impl Tries {
    pub fn new(room: Room, now: Micros) -> Tries {
        Tries {
            room,
            tried: 0,
            nearest: None,
            until: now + TRIED_FOR,
            ended: None,
        }
    }

    /// `ops` with the thing at the next spot; none when no more is tried.
    pub fn next(&mut self, ops: &[Op], now: Micros) -> Option<Vec<Op>> {
        let (at, _) = self.room.spots.get(self.tried)?;
        if ops.len() > OPS_MOST {
            self.ended = Some("for so large an edit");
            return None;
        }
        if now >= self.until {
            self.ended = Some("in the half second there was for it");
            return None;
        }
        let ops = self.room.put(ops, *at)?;
        self.tried += 1;
        Some(ops)
    }

    /// The spot tried last was refused for `r`.
    pub fn refused(&mut self, r: &Refused) {
        self.nearest.get_or_insert_with(|| {
            // What it found, without what to do about it there.
            let found = r.detail.split("; ").next().unwrap_or_default();
            let mut end = found.len().min(WHY_MOST);
            while !found.is_char_boundary(end) {
                end -= 1;
            }
            let cut = if end < found.len() { "..." } else { "" };
            format!("{}: {}{cut}", r.name, &found[..end])
        });
    }

    /// The edit's refusal, with the spot tried last when it `passed`, in words and as a fact; else with why none is named.
    pub fn over(self, passed: bool) -> (Refused, Option<NextStep>) {
        let last = self.tried.checked_sub(1).filter(|_| passed);
        if let Some((at, words)) = last.and_then(|k| self.room.spots.get(k)) {
            return (self.room.saying(words), self.room.fact(*at));
        }
        let near = SPOT_REACH / 1_000_000;
        let why = if self.room.opening {
            "no free spot is named for a door or a window".to_owned()
        } else if self.room.stopped {
            format!("the search for a free spot stopped after {SEARCH_TESTS} box tests")
        } else if self.room.spots.is_empty() {
            format!("no free spot within {near} m")
        } else if self.room.op.is_none() {
            "no free spot is named, for the edit gives it no position of its own".to_owned()
        } else {
            let ended = self.ended.map_or(String::new(), |e| format!(" {e}"));
            let nearest = self.nearest.map_or(String::new(), |n| {
                format!(
                    ", {} of the nearest tried and refused, the first {n}",
                    self.tried
                )
            });
            format!("no spot within {near} m was found that the world would take{ended}{nearest}")
        };
        (self.room.saying(&why), None)
    }
}

/// The refusal of a try whose check says that it would shut something off; none where it says nothing of the kind.
pub fn shuts(said: Option<&crate::undo::said::Said>) -> Option<Refused> {
    let said = said?;
    let shuts = said
        .left
        .iter()
        .any(|n| n.as_str() == crate::shuts::SHUTS_OFF);
    shuts.then(|| Refused {
        op: None,
        name: SHUTS,
        detail: said.words.clone(),
    })
}
