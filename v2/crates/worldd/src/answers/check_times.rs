//! #9568: how long each check of a crew's load took on the edit checker's thread, said in the log as its answer is
//! read. It measures only: nothing is decided by it. It names the load and the act by their ids and the answer by its
//! name, never a body or a place.
use super::*;
use replica::world_model::show;

/// When a check was sent to the checker's thread, when that thread began it, and when it had its answer.
pub struct Times {
    asked: Instant,
    begun: Option<Instant>,
    ended: Option<Instant>,
}

impl Times {
    pub(super) fn asked() -> Self {
        Self {
            asked: Instant::now(),
            begun: None,
            ended: None,
        }
    }

    pub(super) fn begun(&mut self) {
        self.begun = Some(Instant::now());
    }

    pub(super) fn ended(&mut self) {
        self.ended = Some(Instant::now());
    }

    /// Its three spans in ms as the answer is read at `read`: waiting for the thread, on it, and until it was read.
    /// `None` for one the thread never answered.
    fn spans(&self, read: Instant) -> Option<[u128; 3]> {
        let (begun, ended) = (self.begun?, self.ended?);
        let ms = |from: Instant, to: Instant| to.saturating_duration_since(from).as_millis();
        Some([ms(self.asked, begun), ms(begun, ended), ms(ended, read)])
    }
}

/// The step's name in the log, for the checks of a carried load and of a joined build's parts: `None` for its other steps.
fn step(step: crate::assembly::Step) -> Option<&'static str> {
    use crate::assembly::Step;
    match step {
        Step::Probe => Some("judge"),
        Step::GenericLift => Some("lift"),
        Step::Together => Some("lifts"),
        Step::GenericLanding => Some("landing"),
        Step::LetDown => Some("let-down"),
        Step::Forced => Some("step"),
        Step::Laid => Some("lay-down"),
        Step::Taken => Some("take"),
        Step::Seated => Some("put-in"),
        _ => None,
    }
}

/// `worldd: carry.check: <step> <load> act <act>: waited <ms>, checked <ms>, read after <ms>, at <world µs>: <answer>`
fn line(
    step: &str,
    (load, act): (Option<Id>, Option<Id>),
    [waited, checked, read]: [u128; 3],
    now: Micros,
    answer: &str,
) -> String {
    let id = |id: Option<Id>| id.map_or_else(|| "-".into(), show);
    format!(
        "worldd: carry.check: {step} {} act {}: waited {waited} ms, checked {checked} ms, read after {read} ms, at {now}: {answer}",
        id(load),
        id(act)
    )
}

/// Says how long check `r` took, `of` which load and for which act, and what came of it: `answer` is `clear`, `written`
/// or a refusal's name.
pub(super) fn say_checked(
    r: &crate::assembly::Ready,
    of: (Option<Id>, Option<Id>),
    times: Option<&Times>,
    answer: &str,
    now: Micros,
) {
    if let (Some(step), Some(spans)) = (step(r.step), times.and_then(|t| t.spans(Instant::now()))) {
        eprintln!("{}", line(step, of, spans, now, answer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checks_line_gives_its_three_spans_and_its_answer() {
        let asked = Instant::now();
        let after = |ms| asked + Duration::from_millis(ms);
        let mut t = Times {
            asked,
            begun: Some(after(120)),
            ended: None,
        };
        assert_eq!(t.spans(after(500)), None, "no answer yet");
        t.ended = Some(after(420));
        let spans = t.spans(after(450)).expect("answered");
        assert_eq!(spans, [120, 300, 30]);
        assert_eq!(
            line("judge", (None, None), spans, 7, "clear"),
            "worldd: carry.check: judge - act -: waited 120 ms, checked 300 ms, read after 30 ms, at 7: clear"
        );
    }

    #[test]
    fn a_joined_builds_checks_of_a_part_are_said() {
        use crate::assembly::Step;
        assert_eq!(step(Step::GenericLanding), Some("landing"));
        assert_eq!(step(Step::Laid), Some("lay-down"));
        assert_eq!(step(Step::Seated), Some("put-in"));
        assert_eq!(step(Step::Taken), Some("take"));
        assert_eq!(step(Step::Forced), Some("step"));
        assert_eq!(step(Step::Retired), None);
    }
}
