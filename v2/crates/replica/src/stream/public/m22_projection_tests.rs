use super::*;
use crate::effects::{FIXTURE_HEADER, FIXTURES, fixture_bytes};
use crate::views::Redactions;

/// Rows kept effect by effect equal the whole projection after each effect of every fixture (#5577): its value,
/// its digest, whether anything but field 1 changed, and the observation's delta. Where the whole projection
/// refuses, the rows are never told alone.
fn kept_rows_match(redactions: &Redactions, mark: Option<Id>) -> (usize, usize) {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let root = header
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .unwrap();
    let whole = |s: &State| project(&header, s).map(|v| redactions.scrub(v));
    let start = State::start(header.zone, root.clone());
    let (mut base, mut alone, mut refused) = (start.clone(), 0, 0);
    for (name, text) in FIXTURES {
        let part = Part::read(&fixture_bytes(text).unwrap()).unwrap();
        let mut state = if name == "0-base" {
            start.clone()
        } else {
            base.clone()
        };
        // A text reference in every node's fields, which the scrub marks removed when it is on the list.
        for n in state.nodes.values_mut().filter(|_| mark.is_some()) {
            std::sync::Arc::make_mut(&mut n.fields).insert(
                900,
                Value::Map(BTreeMap::from([(21, mark.unwrap().to_value())])),
            );
        }
        let mut before = whole(&state).unwrap();
        let mut p = Projection::new(&header, &state, before.clone()).unwrap();
        for e in &part.effects {
            let prior = state.clone();
            state.apply_entry(&header, e).unwrap();
            let told = touched(e, &prior).and_then(|t| p.rows(&header, &state, redactions, &t));
            let Ok(after) = whole(&state) else {
                assert!(told.is_none(), "{name}: told alone where the whole refuses");
                refused += 1;
                break;
            };
            alone += usize::from(told.is_some());
            let rows = told.unwrap_or_else(|| p.whole(&header, &state, after.clone()).unwrap());
            let mut a = map(&after).unwrap().clone();
            let mut b = map(&before).unwrap().clone();
            a.remove(&1);
            b.remove(&1);
            assert_eq!(p.changes(&rows), a != b, "{name}: changes");
            p.commit(rows);
            assert_eq!(p.value().unwrap(), after, "{name}: value");
            assert_eq!(p.digest(), digest(&after).unwrap(), "{name}: digest");
            assert_eq!(
                p.observe().unwrap(),
                observation_delta(&header, &before, &after).unwrap(),
                "{name}: delta"
            );
            before = after;
        }
        if name == "0-base" {
            base = state;
        }
    }
    (alone, refused)
}

#[test]
fn m22_rows_kept_match_the_whole_projection_after_every_fixture_effect() {
    let (alone, _) = kept_rows_match(&Redactions::default(), None);
    assert!(alone > 0, "some effects are told row by row");
}

#[test]
fn m22_rows_kept_match_the_whole_projection_with_every_reference_redacted() {
    let r = Id::new(crate::ids::Scope([0x5a; 16]), 1).unwrap();
    let (alone, _) = kept_rows_match(&Redactions::new([r]), Some(r));
    assert!(alone > 0, "some effects are told row by row");
}
