//! Whether a state field a library's entry no longer has may go from a world's own entry of the kind (#7412), read from
//! the world itself.
//!
//! An entry declares a state field and its default; a thing carries the field only once something wrote it: a form, a
//! maker, an edit, or the seed. So a field that is gone holds the change only when
//!
//! - not everyone may see it (`open`): what says who may goes with the field, and a value may be written until the
//!   restart that reads the new entry; or
//! - the kind has roles: its open activity goes on over the restart, by the new entry's forms, from what the old one's
//!   left in it; or
//! - a thing of the kind carries it ([`Things`]). The value is never taken from the thing; or
//! - an entry the world keeps may read it ([`reads`]): the world's own, one held itself, or a creator's.
//!
//! What is read is every node of the world, whatever it is in: its newest checkpoint, then the log's whole records after
//! it, up to when the plan is made. That is the things on the ground, in hands, in slots, in closed containers and on
//! their way to another zone. A removed thing is in neither, and the edits that could bring one back are in memory only,
//! so none outlives the restart that reads the new entries. A stock's things not yet taken are made from the entries. A
//! template's worlds have folders of their own.
//!
//! What a thing is given between the plan and that restart stays on it, read by nothing. A later entry that gave its
//! number to a new field would read it as that field's, so a number once used must not be used again.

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
        // Read again once: a running world may put a new checkpoint or a shorter log in place between the two reads.
        let world = serve::on_disk(dir).or_else(|_| serve::on_disk(dir))?;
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

/// Whether everyone may see state field `field` of `entry`: its own audience says so, and the entry's `closed` section
/// does not name it.
pub(crate) fn open(entry: &Json, field: &str, was: &Json) -> bool {
    let rule = was.get("audience").and_then(|a| a.get("rule"));
    let shut = entry.get("closed").and_then(|c| c.get("fields"));
    let mut shut = shut.and_then(Json::arr).unwrap_or(&[]).iter();
    rule.and_then(Json::str) == Some("everyone") && !shut.any(|f| f.str() == Some(field))
}

/// Whether `entry` may read field `field` of a thing of another kind: it says the name anywhere but where it declares a
/// state field of its own, or a form of it runs code (`hatch`), which reads what no walk of the entry shows. Wide on
/// purpose: an entry that only shares the word holds the field too.
pub(crate) fn reads(entry: &Json, field: &str) -> bool {
    fn says(v: &Json, word: &str) -> bool {
        match v {
            Json::Obj(o) => o.iter().any(|(k, v)| k == word || says(v, word)),
            Json::Arr(a) => a.iter().any(|v| says(v, word)),
            v => v.str() == Some(word),
        }
    }
    fn code(v: &Json) -> bool {
        match v {
            Json::Obj(o) => o.iter().any(|(k, v)| k == "hatch" || code(v)),
            Json::Arr(a) => a.iter().any(code),
            _ => false,
        }
    }
    let sections = entry.obj().unwrap_or(&[]);
    sections.iter().any(|(section, v)| match section.as_str() {
        "state" => v
            .obj()
            .unwrap_or(&[])
            .iter()
            .any(|(_, own)| says(own, field)),
        "forms" => code(v) || says(v, field),
        _ => says(v, field),
    })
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
        let pours = of(r#"{"state":{"level":{"n":28}},"forms":{"pour":{"effects":[
                {"change":"transfer","field":"level","into_field":"soup"}]}}}"#);
        assert!(reads(&pours, "soup"));
        assert!(reads(&pours, "level"), "the same name at both ends");
        assert!(!reads(&pours, "stand_mm"));
        let has = of(r#"{"state":{"level":{"n":28,"type":"int"}}}"#);
        assert!(!reads(&has, "level"), "only declared");
        let shows = of(r#"{"looks":{"shows":{"link":"follows","field":"slide"}}}"#);
        assert!(reads(&shows, "slide"));
        let stock = of(r#"{"stock":{"books":{"kind":"eden:book","carries":["title"]}}}"#);
        assert!(reads(&stock, "title"));
        let runs = of(r#"{"forms":{"move":{"hatch":{"code":"x"}}}}"#);
        assert!(reads(&runs, "anything"), "code");
        let named = of(r#"{"points":{"hatch":{"at_mm":[0,0,0]}}}"#);
        assert!(!reads(&named, "anything"));
    }

    #[test]
    fn i7412_a_field_is_open_when_everyone_may_see_it() {
        let of = |text: &str| json::parse(text).unwrap();
        let all = of(r#"{"n":62,"audience":{"rule":"everyone"}}"#);
        let some = of(r#"{"n":62,"audience":{"rule":"linked","link":"player"}}"#);
        let plain = of(r#"{"kind":"a:b"}"#);
        assert!(open(&plain, "x", &all));
        assert!(!open(&plain, "x", &some));
        assert!(!open(&plain, "x", &of(r#"{"n":62}"#)), "none said");
        let shut = of(r#"{"closed":{"audience":{"rule":"creator"},"fields":["x"]}}"#);
        assert!(!open(&shut, "x", &all));
        assert!(open(&shut, "y", &all));
    }
}
