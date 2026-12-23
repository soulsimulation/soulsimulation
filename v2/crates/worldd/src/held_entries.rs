//! Whether a state field a library's entry no longer has may go from a world's own entry of the kind (#7412), read from
//! the world itself.
//!
//! An entry declares a state field and its default; a thing carries the field only once something wrote it: a form, a
//! maker, an edit, or the seed. So a field that is gone holds the change only when
//!
//! - a thing of the kind carries it ([`Things`]). The value is never taken from the thing, and never left there under an
//!   entry without the field: what says who may see it goes with the field; or
//! - an entry the world keeps reads it at the other end of a transfer or a link, or in what a stock's things carry
//!   ([`reads`]): the world's own, one held itself, or a creator's.
//!
//! What is read is every node of the world, whatever it is in: its newest checkpoint, then the log after it, up to when
//! the plan is made. That is the things on the ground, in hands, in slots, in closed containers and on their way to
//! another zone. A removed thing is in neither, and the edits that could bring one back are in memory only, so none
//! outlives the restart that reads the new entries. A stock's things not yet taken are made from the entries. A
//! template's worlds have folders of their own. What a thing is given between the plan and that restart stays on it,
//! read by nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use replica::encode::Value;
use replica::kinds::defined;
use replica::rules::json::Value as Json;
use replica::world_model::plain;

use crate::serve;

/// The world's things, as far as the entries go.
#[derive(Default)]
pub(crate) struct Things {
    /// How many nodes carry each field, by the kind (and the entry) they are of.
    carry: BTreeMap<String, BTreeMap<u64, usize>>,
    /// Each creator's kind defined in the world, and its record.
    made: Vec<(String, Json)>,
}

impl Things {
    /// Those of the world at `dir`, which may be running: its folder is only read.
    pub fn read(dir: &Path) -> Result<Things, String> {
        let world = serve::on_disk(dir)?;
        let state = world.tree().to_state();
        let mut out = Things::default();
        let away = state.in_flight.values().flat_map(|f| f.nodes.values());
        for n in state.nodes.values().chain(away) {
            out.add(n.kind.as_str(), &n.fields);
        }
        for (_, full, bytes) in defined::nodes(world.tree()) {
            if let Some(d) = defined::stored(&full, &bytes) {
                out.made.push((plain(&full).to_owned(), d.entry.clone()));
            }
        }
        Ok(out)
    }

    /// A node counts for its kind, for the thing an activity's kind is named after, and for the entry it borrows.
    fn add(&mut self, kind: &str, fields: &BTreeMap<u64, Value>) {
        let of = |k: &str| {
            let k = plain(k);
            k.strip_suffix("_activity").unwrap_or(k).to_owned()
        };
        let mut names = BTreeSet::from([of(kind)]);
        if let Some(Value::Text(entry)) = fields.get(&import_eden::F_ENTRY) {
            names.insert(of(entry.as_str()));
        }
        for name in names {
            let carry = self.carry.entry(name).or_default();
            for n in fields.keys() {
                *carry.entry(*n).or_default() += 1;
            }
        }
    }

    /// How many things of `kind` carry field `n`.
    pub fn carrying(&self, kind: &str, n: u64) -> usize {
        let of = self.carry.get(kind).and_then(|c| c.get(&n));
        of.copied().unwrap_or(0)
    }

    /// The creators' kinds, by plain name, and their records.
    pub fn made(&self) -> &[(String, Json)] {
        &self.made
    }
}

/// Whether `entry` may read field `field` of a thing of another kind: where a transfer lands (`into_field`), what a
/// stock's things carry (`carries`), or a `field` it does not declare itself. By the name alone, whatever kind is at the
/// other end.
pub(crate) fn reads(entry: &Json, field: &str) -> bool {
    fn walk(v: &Json, field: &str, own: bool) -> bool {
        match v {
            Json::Obj(o) => o.iter().any(|(k, v)| match k.as_str() {
                "into_field" if v.str() == Some(field) => true,
                "field" if v.str() == Some(field) => !own,
                "carries" => v
                    .arr()
                    .unwrap_or(&[])
                    .iter()
                    .any(|c| c.str() == Some(field)),
                _ => walk(v, field, own),
            }),
            Json::Arr(a) => a.iter().any(|v| walk(v, field, own)),
            _ => false,
        }
    }
    let own = entry.get("state").is_some_and(|s| s.get(field).is_some());
    walk(entry, field, own)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::encode::Name;
    use replica::rules::json;

    /// A thing counts for its own kind and for the entry it borrows, and a kind of no thing carries nothing.
    #[test]
    fn i7412_a_thing_counts_for_its_kind_and_for_the_entry_it_borrows() {
        let mut t = Things::default();
        let entry = Value::Text(Name::new("eden:chair").unwrap());
        t.add(
            "mars:seat@00",
            &BTreeMap::from([(import_eden::F_ENTRY, entry), (62, Value::Uint(0))]),
        );
        t.add("eden:chair@11", &BTreeMap::from([(62, Value::Uint(5))]));
        t.add("eden:chair_activity@22", &BTreeMap::new());
        assert_eq!(t.carrying("eden:chair", 62), 2);
        assert_eq!(t.carrying("mars:seat", 62), 1);
        assert_eq!(t.carrying("eden:chair", 63), 0);
        assert_eq!(t.carrying("eden:bench", 62), 0);
    }

    #[test]
    fn i7412_an_entry_reads_a_field_of_another_kind() {
        let of = |text: &str| json::parse(text).unwrap();
        let pours = of(
            r#"{"state":{"level":{"n":28}},"forms":{"pour":{"effects":[{"change":"transfer","field":"level","into_field":"soup"}]}}}"#,
        );
        assert!(reads(&pours, "soup"));
        assert!(!reads(&pours, "level"), "its own");
        assert!(!reads(&pours, "stand_mm"));
        let shows = of(r#"{"looks":{"shows":{"link":"follows","field":"slide"}}}"#);
        assert!(reads(&shows, "slide"));
        let stock = of(r#"{"stock":{"books":{"kind":"eden:book","carries":["title"]}}}"#);
        assert!(reads(&stock, "title"));
    }
}
