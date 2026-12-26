//! #10427: every job of the edit checker is answered by name. Whoever asked for one whose check fails is told
//! [`EDIT_FAILED`], why, and what to do next; nothing of it is written, and the next job is checked as ever.
//!
//! What the world asks again by itself, a crew's step ([`crate::assembly::Ready`]), is checked once more at once and
//! then ever less often ([`Failed`]), as an answer that stays the same needs no new check.
use super::*;
use crate::assembly::{Ready, Step};

/// Called with a job's name as a debug build's checker begins it ([`Config::test_check_begins`]).
#[cfg(any(test, debug_assertions))]
pub(super) type BeginsHook = Box<dyn Fn(&str) + Send>;

/// A thing made whose place could not be worked out.
pub(super) const MAKE: &str =
    "its place could not be worked out, and nothing was made; next: ask again from another place";
/// A form's move of a thing walkers go round whose ground could not be worked out.
pub(super) const HELD: &str = "what it does to the ground could not be worked out, and nothing was changed; next: ask \
     again, from another place if it says so twice";
/// A set-down whose place could not be worked out.
pub(super) const SET_DOWN: &str = "its place could not be worked out; next: ask for another place";
/// A change of body whose room could not be worked out.
pub(super) const WEAR: &str = "whether the new body has room here could not be worked out, and the body is as it was; \
     next: walk to an open place and ask again, or choose another body";
/// An edit whose bodies could not be placed again.
pub(super) const PLACED: &str =
    "where those about it stand could not be worked out, and nothing was written; next: ask again";
/// A crew's landing that could not be worked out at its end.
const LANDING: &str = "how the load comes to rest could not be worked out; it is set down where it is as soon as \
     nobody is in its way; next: look at it again before you ask for more";
/// Any other step of a crew.
const STEP: &str = "this step could not be worked out, and nothing of it was written; next: do it at another place, or \
     here later: the same step is looked at again after 10 seconds, then ever less often, 5 minutes apart at most";

/// What the asker of a crew's step is told.
pub(super) fn of_step(step: Step) -> &'static str {
    match step {
        Step::GenericLanding => LANDING,
        _ => STEP,
    }
}

/// The refusal of a job whose check failed.
pub(super) fn failed(words: &str) -> Refusal {
    Refusal {
        name: EDIT_FAILED,
        detail: words.into(),
    }
}

/// How the checker's thread does each job.
#[derive(Default)]
pub(super) struct Jobs {
    #[cfg(any(test, debug_assertions))]
    pub(super) begins: Option<BeginsHook>,
}

impl Jobs {
    /// What `job` comes to; `None`, said in the log by its `name`, when it failed.
    pub(super) fn caught<T>(&self, name: &str, job: impl FnOnce() -> T) -> Option<T> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            #[cfg(any(test, debug_assertions))]
            if let Some(begins) = &self.begins {
                begins(name);
            }
            job()
        }))
        .map_err(|p| eprintln!("worldd: {EDIT_FAILED}: {name}: {}", panic_text(p.as_ref())))
        .ok()
    }

    /// [`Jobs::caught`] for a job that works on `town`: failed, it is refused with `words`, and the town is built whole
    /// again for the next, its classes prepared (#6285).
    pub(super) fn on_town<T, E: From<Refusal>>(
        &self,
        town: &mut buildsafe::TownCopy,
        (name, words): (&str, &str),
        job: impl FnOnce(&mut buildsafe::TownCopy) -> Result<T, E>,
    ) -> Result<T, E> {
        self.caught(name, || job(town)).unwrap_or_else(|| {
            town.reset();
            Err(failed(words).into())
        })
    }
}

/// How long a crew's step whose check failed twice is not checked again; twice as long after each more, up to
/// [`WAIT_MOST`].
pub(super) const WAIT: Micros = 10_000_000;
const WAIT_MOST: Micros = 300_000_000;

/// The crews' steps whose last check failed, each by its crew, what it is, and where its things would be: elsewhere it is
/// another step, checked at once.
#[derive(Default)]
pub(super) struct Failed(Vec<Failure>);

struct Failure {
    activity: Id,
    step: Step,
    goes: Vec<(Id, Pose)>,
    /// How often in a row, and when last.
    times: u32,
    last: Micros,
}

impl Failure {
    fn is(&self, r: &Ready) -> bool {
        self.activity == r.activity && self.step == r.step && self.goes == goes(r)
    }

    /// When it may be checked again.
    fn next(&self) -> Micros {
        match self.times.checked_sub(2) {
            None => self.last,
            Some(more) => self.last + WAIT.saturating_mul(1 << more.min(8)).min(WAIT_MOST),
        }
    }
}

/// Where the things of `r` would be.
fn goes(r: &Ready) -> Vec<(Id, Pose)> {
    let mut out = Vec::new();
    for e in &r.effects {
        match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. }) => out.push((*node, *pose)),
            Body::Changes(changes) => out.extend(changes.iter().filter_map(|c| match &c.change {
                Change::Reparent { node, pose, .. } => Some((*node, *pose)),
                _ => None,
            })),
            _ => {}
        }
    }
    out
}

impl Failed {
    /// Whether `r` is refused at `now` as it was before, without a check.
    pub(super) fn waits(&self, r: &Ready, now: Micros) -> bool {
        self.0.iter().any(|f| f.is(r) && now < f.next())
    }

    /// The check of `r` came back at `now`: how often in a row it has failed, none when it did not.
    pub(super) fn checked(&mut self, r: &Ready, failed: bool, now: Micros) -> u32 {
        let was = self.0.iter().find(|f| f.is(r)).map_or(0, |f| f.times);
        // One long past its wait is forgotten too: its crew may be gone.
        self.0.retain(|f| !f.is(r) && now < f.next() + WAIT_MOST);
        if !failed {
            return 0;
        }
        self.0.push(Failure {
            activity: r.activity,
            step: r.step,
            goes: goes(r),
            times: was + 1,
            last: now,
        });
        was + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Micros = 1_000_000;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    /// Crew 1's step `step` that puts thing 2 down at `x` µm, planned at `at`.
    fn put(step: Step, x: i64, at: Micros) -> Ready {
        let pose = Pose {
            frame: Frame {
                node: id(3),
                slot: None,
            },
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: id(3),
                height: 0,
            },
        };
        Ready {
            by: None,
            activity: id(1),
            step,
            effects: vec![Effect {
                envelope: Envelope {
                    sequence: 0,
                    at,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: id(2),
                },
                body: Body::Transfer(TransferRec::Leave {
                    transfer: id(u64::try_from(at).unwrap()),
                    node: id(2),
                    lineage: Scope([7; 16]),
                    zone: id(0),
                    pose,
                }),
                events: None,
                rest: Rest::new(),
            }],
            holders: Vec::new(),
        }
    }

    /// Asked again on every tick for an hour, a step that always fails is checked once more at once and then after 10 s,
    /// 20 s, 40 s and so on, 5 minutes at most.
    #[test]
    fn i10427_a_step_that_keeps_failing_is_checked_ever_less_often() {
        let (mut f, mut checked) = (Failed::default(), Vec::new());
        for now in (0..3600 * S).step_by(50_000) {
            let r = put(Step::Probe, 0, now);
            if !f.waits(&r, now) {
                checked.push(now);
                assert_eq!(f.checked(&r, true, now) as usize, checked.len());
            }
        }
        let waits: Vec<_> = checked.windows(2).map(|w| (w[1] - w[0]) / 1000).collect();
        assert_eq!(waits[..6], [50, 10_000, 20_000, 40_000, 80_000, 160_000]);
        assert!(waits[6..].iter().all(|w| *w == 300_000), "{waits:?}");
    }

    /// Another place, another step and another crew are checked at once; one that is worked out is forgotten.
    #[test]
    fn i10427_only_the_same_step_to_the_same_place_waits() {
        let mut f = Failed::default();
        let r = put(Step::Probe, 0, 0);
        assert_eq!(f.checked(&r, true, 0), 1);
        assert!(!f.waits(&r, 1), "once more at once");
        assert_eq!(f.checked(&r, true, 1), 2);
        assert!(f.waits(&put(Step::Probe, 0, 2), 2));
        assert!(!f.waits(&put(Step::Probe, 1, 2), 2), "elsewhere");
        assert!(!f.waits(&put(Step::GenericLanding, 0, 2), 2), "its end");
        let mut other = put(Step::Probe, 0, 2);
        other.activity = id(4);
        assert!(!f.waits(&other, 2), "another crew");
        assert_eq!(f.checked(&r, false, 11 * S), 0);
        assert!(!f.waits(&r, 11 * S) && f.0.is_empty(), "worked out");
    }

    /// A job that fails is refused by name with its words, and the next one is done.
    #[test]
    fn i10427_a_failed_job_is_refused_and_the_next_is_done() {
        let jobs = Jobs {
            begins: Some(Box::new(|name| assert!(name != "bad", "as the test asks"))),
        };
        let mut town = buildsafe::TownCopy::new(BTreeMap::new());
        let said: R<u8> = jobs.on_town(&mut town, ("bad", STEP), |_| Ok(1));
        let said = said.unwrap_err();
        assert_eq!((said.name, &*said.detail), (EDIT_FAILED, STEP));
        let next: R<u8> = jobs.on_town(&mut town, ("good", STEP), |_| Ok(2));
        assert_eq!(next.unwrap(), 2);
        assert_eq!(jobs.caught("bad", || 3), None);
        for words in [MAKE, HELD, SET_DOWN, WEAR, PLACED, LANDING, STEP] {
            assert!(words.contains("; next: "), "a next step: {words}");
            assert!(words.len() <= replica::intents::DETAIL_MOST, "{words}");
        }
    }
}
