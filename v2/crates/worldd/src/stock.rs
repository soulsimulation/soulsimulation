//! A world's stock and its libraries (#4837): what its containers hold when it starts, assigned by rule
//! (`souls-world-stock/1`, `content/worlds/<world>/stock.json`), and the library rows a yielded thing carries by
//! reference (`souls-library/1`, `content/library/<name>.json`: a book's title and first page). No code here names a
//! kind, a field or a library.
//!
//! - **In the world's folder.** `worldd seed --stock <stock.json>` keeps the file as `stock.json` and each library it
//!   names as `library/<name>.json`; every start reads them ([`Data::read`]). A world with no `stock.json` has no stock
//!   here: a take makes its kind with no carried fields, as before. A kept copy seeds again as it is (`seed --stock
//!   <folder>/stock.json`: [`Data::load`] reads a `library/` beside the file first), as a reseed does.
//! - **Each copy's row** is worked out from the facts at each start ([`World::of`]), in the facts' order (the
//!   template's): a copy's room is the room slot it, or a thing it stands in, holds (`slot.room`); its building is its
//!   outermost holder's name; its name its own. A row's `where` matches each named key by prefix (all keys given;
//!   `{}` matches every copy), and the first row of the copy's entry that matches is its row. A row's copies are
//!   numbered 0, 1, 2 in that order.
//! - **A row naming a stock** (a section of its entry: `{kind, count, take, carries}`) makes each copy a stocked
//!   container ([`sim::forms::Stocked`]): its pile holds `count` rows of the draw's pool from `k * count`, and a take
//!   yields the row at the top. Each copy starts with the row's `count` written into its count field, within the
//!   field's range (0 included), a row with no library too ([`World::counts`]); each take lowers it by one (#6369).
//!   **A row naming none** names copies of a yielded kind placed in the world: each
//!   carries the top row of its own pile, written into the import when the world is seeded ([`World::placed`]).
//! - **A container no row names** has the pile its entry gives (#11584): the stock section's own `draw`, as large as the
//!   count field's default, where there is such a library: the world's own, else the one this program brings. So a world made before a row was written, whose own stock
//!   file nothing changes, gets it with the entry; and a container that a creator puts down later has one too.
//! - **The pool** is the library's rows whose tags meet the draw's (all rows with none), in library order. A row's
//!   carried fields are the yielded kind's text fields the stock names, each a reference (`{21: id}`, T8) to the row's
//!   words ([`reference`]): made from the library's name, the field's name and the row's place in the library, never
//!   from the words, so the log holds no word of it. Rows are only appended, so a reference keeps its words.
//! - **Served as public words.** A reference's words are the world's own content, everyone's: beside a records
//!   answer they go with the store's public words ([`World::words`], `views::names::attach_words`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use replica::audience::REFERENCE;
use replica::encode::Value;
use replica::ids::{Id, Scope, sha256};
use replica::rules::json::{self, Value as Json};
use replica::tree::Tree;
use sim::forms::{Stocked, Stocks};

type R<T> = Result<T, String>;

/// The stock file in a world's folder, and the folder its libraries are kept in.
pub const FILE: &str = "stock.json";
pub const LIBRARIES: &str = "library";
/// The library every world has that keeps none of its name in its own folder (#11584): one made from a template.
const BOOKS: &str = include_str!("../../../../content/library/books.json");

/// The reference to the words of field `field` of row `row` (its place in the library, from 0) of library `library`:
/// a scope of the library and the field, the row's place plus one its counter.
pub fn reference(library: &str, field: &str, row: usize) -> Option<Id> {
    let h = sha256(format!("souls/library/1\0{library}\0{field}").as_bytes());
    let mut s = [0; 16];
    s.copy_from_slice(&h[..16]);
    Id::new(Scope(s), u64::try_from(row).ok()?.checked_add(1)?)
}

/// A world's stock file and its libraries, as read.
pub struct Data {
    pub stock: Json,
    pub libraries: BTreeMap<String, Json>,
}

impl Data {
    /// The stock file `path` and the libraries it names: each `library/<name>.json` beside the file when there (a world
    /// folder's kept copy, or a release's staged one), else found under the nearest folder above the file that holds
    /// its path (`content/library/books.json` from `content/worlds/eden/stock.json`).
    pub fn load(path: &Path) -> R<Data> {
        let stock = read(path)?;
        let mut libraries = BTreeMap::new();
        for (name, at) in stock.get("libraries").and_then(Json::obj).unwrap_or(&[]) {
            let rel = at
                .str()
                .ok_or(format!("stock-library: {name} names no file"))?;
            let kept = path
                .parent()
                .map(|d| d.join(LIBRARIES).join(format!("{name}.json")));
            let found = kept
                .filter(|p| p.is_file())
                .or_else(|| {
                    path.ancestors()
                        .skip(1)
                        .map(|a| a.join(rel))
                        .find(|p| p.is_file())
                })
                .ok_or(format!(
                    "stock-library: {rel} not found above {}",
                    path.display()
                ))?;
            libraries.insert(name.clone(), read(&found)?);
        }
        Ok(Data { stock, libraries })
    }

    /// The world folder's stock file and libraries (`stock.json`, `library/<name>.json`), and the library this program
    /// brings ([`BOOKS`]) where the world keeps none of that name: a world with no stock file has that one and no row.
    /// Reads only: nothing is written into the world. Always some data, as the start takes it: it has none only where
    /// this fails.
    pub fn read(dir: &Path) -> R<Option<Data>> {
        let path = dir.join(FILE);
        let stock = match path.is_file() {
            true => read(&path)?,
            false => Json::Obj(Vec::new()),
        };
        let mut libraries = BTreeMap::new();
        for (name, _) in stock.get("libraries").and_then(Json::obj).unwrap_or(&[]) {
            let p = dir.join(LIBRARIES).join(format!("{name}.json"));
            libraries.insert(name.clone(), read(&p)?);
        }
        let own = json::parse(BOOKS).map_err(|e| format!("the program's own library: {e}"))?;
        if let Some(name) = own.get("library").and_then(Json::str).map(str::to_owned) {
            libraries.entry(name).or_insert(own);
        }
        Ok(Some(Data { stock, libraries }))
    }

    /// Keeps the stock file and its libraries in world folder `dir`, as [`Data::read`] reads them.
    pub fn keep(&self, dir: &Path) -> R<()> {
        std::fs::create_dir_all(dir.join(LIBRARIES)).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(FILE), self.stock.to_json()).map_err(|e| e.to_string())?;
        for (name, lib) in &self.libraries {
            let p = dir.join(LIBRARIES).join(format!("{name}.json"));
            std::fs::write(&p, lib.to_json()).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        Ok(())
    }
}

fn read(path: &Path) -> R<Json> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    json::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// A world's stock as its start works it out.
#[derive(Default)]
pub struct World {
    /// The stocked containers, by node, and the piles entries give, by entry.
    pub stocks: Arc<Stocks>,
    /// The placed copies of a yielded kind, by node, with the fields each carries.
    pub placed: BTreeMap<Id, BTreeMap<u64, Value>>,
    /// Each stocked copy's count as its row gives it (#6369), by node: its count field and the value, within the
    /// field's least and capacity. A row with no library is here too; one without a `count` is not.
    pub counts: BTreeMap<Id, (u64, Value)>,
    /// Every library row's words, by reference.
    pub words: Arc<BTreeMap<Id, Vec<u8>>>,
    /// The rows left out, each with why: an entry, a stock, a field or a library the world lacks.
    pub notes: Vec<String>,
}

/// A facts thing as a row's `where` reads it.
struct Copy<'a> {
    id: &'a str,
    name: &'a str,
    room: Option<&'a str>,
    building: Option<&'a str>,
}

fn copies(facts: &Json) -> Vec<Copy<'_>> {
    let things = facts.get("things").and_then(Json::arr).unwrap_or(&[]);
    let by: BTreeMap<&str, &Json> = things
        .iter()
        .filter_map(|t| Some((t.get("id")?.str()?, t)))
        .collect();
    let parent = |t: &Json| by.get(t.get("parent")?.str()?).copied();
    things
        .iter()
        .filter_map(|t| {
            let id = t.get("id")?.str()?;
            // Its room: the room slot it, or the nearest thing holding it, holds; its building: its outermost holder.
            let (mut room, mut at, mut outer) = (None, Some(t), None);
            for _ in 0..64 {
                let Some(c) = at else { break };
                if room.is_none() {
                    room = c
                        .get("slot")
                        .and_then(|s| s.get("room"))
                        .and_then(Json::str);
                }
                if !std::ptr::eq(c, t) {
                    outer = Some(c);
                }
                at = parent(c);
            }
            Some(Copy {
                id,
                name: t.get("name").and_then(Json::str).unwrap_or(""),
                room,
                building: outer.and_then(|o| o.get("name")).and_then(Json::str),
            })
        })
        .collect()
}

/// Whether row `row`'s `where` matches copy `c`: each key it names matches by prefix.
fn matches(row: &Json, c: &Copy<'_>) -> bool {
    row.get("where")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .all(|(key, prefixes)| {
            let of = match key.as_str() {
                "room" => c.room,
                "name" => Some(c.name),
                "building" => c.building,
                _ => None,
            };
            of.is_some_and(|v| {
                prefixes
                    .arr()
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(Json::str)
                    .any(|p| v.starts_with(p))
            })
        })
}

/// A whole number as a field's value.
fn whole(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

fn int(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok(),
        _ => None,
    }
}

/// The number entry `entry` gives its state field `field`.
fn field_n(entry: &Json, field: &str) -> Option<u64> {
    int(entry.get("state")?.get(field)?.get("n")).and_then(|n| u64::try_from(n).ok())
}

/// The rows draw `draw` gives a thing of entry `yielded` that carries `carries`: each row's fields as references to its
/// library's words. None where the draw names no library; why, where the world lacks the library or the kind a field.
fn pool_of(
    data: &Data,
    draw: &Json,
    yielded: &Json,
    carries: &[String],
) -> R<Option<Vec<BTreeMap<u64, Value>>>> {
    let Some(lib) = draw.get("library").and_then(Json::str) else {
        return Ok(None);
    };
    let l = data
        .libraries
        .get(lib)
        .ok_or_else(|| format!("no library {lib}"))?;
    let key = l.get("library").and_then(Json::str).unwrap_or(lib);
    let tags: Vec<&str> = draw
        .get("tags")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .filter_map(Json::str)
        .collect();
    let fields: Vec<(u64, &str)> = carries
        .iter()
        .map(|c| field_n(yielded, c).map(|n| (n, c.as_str())))
        .collect::<Option<_>>()
        .ok_or("the kind it yields lacks a carried field")?;
    let mut pool = Vec::new();
    for (r, lr) in l
        .get(key)
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        let has = lr.get("tags").and_then(Json::arr).unwrap_or(&[]);
        if !tags.is_empty() && !has.iter().filter_map(Json::str).any(|t| tags.contains(&t)) {
            continue;
        }
        let mut f = BTreeMap::new();
        for (n, c) in &fields {
            if lr.get(c).and_then(Json::str).is_some() {
                let id = reference(lib, c, r).ok_or("stock-library-too-long")?;
                f.insert(*n, Value::Map(BTreeMap::from([(REFERENCE, id.to_value())])));
            }
        }
        pool.push(f);
    }
    Ok(Some(pool))
}

/// The piles the entries themselves give (#11584), by entry: a stock whose section says what it draws from, as large as
/// its count field's default. A library this world lacks gives none, and its takes carry nothing. The library says how
/// many of its first rows are dealt so (`dealt`; all without it): a row added later changes no pile.
fn by_entry(data: &Data, entries: &[(String, Json)]) -> BTreeMap<String, Stocked> {
    let pile = |e: &Json| -> Option<Stocked> {
        e.get("stock")?.obj()?.iter().find_map(|(_, s)| {
            let kind = s.get("kind")?.str()?;
            let field = s.get("count")?.str()?;
            let carries: Vec<String> = s
                .get("carries")?
                .arr()?
                .iter()
                .filter_map(|c| c.str().map(str::to_owned))
                .collect();
            let yielded = entries.iter().find(|(k, _)| k == kind).map(|(_, y)| y)?;
            let draw = s.get("draw")?;
            let mut pool = pool_of(data, draw, yielded, &carries).ok()??;
            let library = data.libraries.get(draw.get("library")?.str()?)?;
            if let Some(n) = int(library.get("dealt")) {
                pool.truncate(usize::try_from(n).unwrap_or(0));
            }
            let start = int(e.get("state")?.get(field)?.get("default"))?.max(1);
            (!pool.is_empty()).then(|| Stocked {
                kind: kind.to_owned(),
                count: field_n(e, field).unwrap_or(0),
                start,
                offset: 0,
                pool: Arc::new(pool),
            })
        })
    };
    entries
        .iter()
        .filter_map(|(k, e)| Some((k.clone(), pile(e)?)))
        .collect()
}

impl World {
    /// The stock of a world built from `facts` (its things in order), whose import put each facts thing at node
    /// `nodes[<its id>]` in `tree`, over the world's `entries` by kind: the stocked containers, the placed copies'
    /// fields and every library row's words. A row naming an entry, a stock, a field or a library the world lacks is
    /// left out, with why ([`World::notes`]); only facts that are not JSON are refused.
    pub fn of(
        data: &Data,
        facts: &Json,
        nodes: &BTreeMap<String, Id>,
        tree: &Tree,
        entries: &[(String, Json)],
    ) -> R<World> {
        let entry = |name: &str| entries.iter().find(|(k, _)| k == name).map(|(_, e)| e);
        // Every library row's words, by reference: each text column but its id.
        let mut words = BTreeMap::new();
        for (lib, l) in &data.libraries {
            // Rows past a counter's reach have no reference: they are never drawn either.
            let key = l.get("library").and_then(Json::str).unwrap_or(lib);
            for (i, row) in l
                .get(key)
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .enumerate()
            {
                for (col, v) in row.obj().unwrap_or(&[]) {
                    if let (Some(text), true, Some(r)) =
                        (v.str(), col != "id", reference(lib, col, i))
                    {
                        words.insert(r, text.as_bytes().to_vec());
                    }
                }
            }
        }
        // The text fields a yielded kind carries, by the kind: from the first stock (in entry order) yielding it.
        let carries_of = |kind: &str| -> Option<Vec<String>> {
            entries.iter().find_map(|(_, e)| {
                e.get("stock")?.obj()?.iter().find_map(|(_, s)| {
                    (s.get("kind")?.str()? == kind).then(|| {
                        s.get("carries")
                            .and_then(Json::arr)
                            .unwrap_or(&[])
                            .iter()
                            .filter_map(|c| c.str().map(str::to_owned))
                            .collect()
                    })
                })
            })
        };
        let rows = data.stock.get("rows").and_then(Json::arr).unwrap_or(&[]);
        // Each row's pool, its yielded kind's carried fields and, for a stocked row, the container's count field.
        struct Row {
            entry: String,
            kind: String,
            count: Option<u64>,
            /// The row's own `count` for a stocked row, within the count field's least and capacity (0 included).
            seeded: Option<i64>,
            start: i64,
            pool: Arc<Vec<BTreeMap<u64, Value>>>,
        }
        let mut made = Vec::new();
        let mut notes = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            // A row the world cannot read is left out and said, never the world's start refused.
            let one = || -> R<Row> {
                let why = |w: String| format!("stock-row {i}: {w}");
                let name = row
                    .get("entry")
                    .and_then(Json::str)
                    .ok_or(why("no entry".into()))?;
                let holder = entry(name).ok_or(why(format!("{name} is not an entry here")))?;
                let (kind, count, seeded) = match row.get("stock").and_then(Json::str) {
                    Some(s) => {
                        let st = holder
                            .get("stock")
                            .and_then(|x| x.get(s))
                            .ok_or(why(format!("{name} has no stock {s}")))?;
                        let kind = st
                            .get("kind")
                            .and_then(Json::str)
                            .ok_or(why(format!("{s}: no kind")))?;
                        let field = st
                            .get("count")
                            .and_then(Json::str)
                            .ok_or(why(format!("{s}: no count")))?;
                        let n = field_n(holder, field)
                            .ok_or(why(format!("{name} has no field {field}")))?;
                        let def = holder.get("state").and_then(|st| st.get(field));
                        let (min, max) = (
                            int(def.and_then(|d| d.get("min"))).unwrap_or(0),
                            int(def.and_then(|d| d.get("max"))).unwrap_or(i64::MAX),
                        );
                        let seeded = int(row.get("count")).map(|c| c.clamp(min, max.max(min)));
                        (kind.to_owned(), Some(n), seeded)
                    }
                    None => (name.to_owned(), None, None),
                };
                let start = int(row.get("count")).unwrap_or(1).max(1);
                let carries = carries_of(&kind).unwrap_or_default();
                let draw = row.get("draw");
                let pool = match draw {
                    Some(d) if !carries.is_empty() => {
                        let yielded =
                            entry(&kind).ok_or(why(format!("{kind} is not an entry here")))?;
                        pool_of(data, d, yielded, &carries)
                            .map_err(why)?
                            .unwrap_or_default()
                    }
                    _ => Vec::new(),
                };
                Ok(Row {
                    entry: name.to_owned(),
                    kind,
                    count,
                    seeded,
                    start,
                    pool: Arc::new(pool),
                })
            };
            made.push(one().unwrap_or_else(|e| {
                notes.push(e);
                Row {
                    entry: String::new(),
                    kind: String::new(),
                    count: None,
                    seeded: None,
                    start: 1,
                    pool: Arc::default(),
                }
            }));
        }
        let (mut stocks, mut placed, mut counts) =
            (Stocks::new(), BTreeMap::new(), BTreeMap::new());
        let mut numbered = vec![0u64; made.len()];
        for c in copies(facts) {
            let Some(node) = nodes.get(c.id).copied() else {
                continue;
            };
            let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
                continue;
            };
            let name = import_eden::entry_name(n.kind().as_str(), n.fields()).to_owned();
            let Some(i) = (0..made.len()).find(|&i| made[i].entry == name && matches(&rows[i], &c))
            else {
                continue;
            };
            let (row, k) = (&made[i], numbered[i]);
            numbered[i] += 1;
            // Its count as its row gives it, a row with no library (apples, pies, logs) included (#6369).
            if let (Some(field), Some(c)) = (row.count, row.seeded) {
                counts.insert(node, (field, whole(c)));
            }
            // A stocked copy its row gives no library stays one that carries nothing: its entry's draw is not for it.
            if row.pool.is_empty() && row.count.is_none() {
                continue;
            }
            let s = Stocked {
                kind: row.kind.clone(),
                count: row.count.unwrap_or(0),
                start: row.start,
                offset: k.saturating_mul(row.start as u64),
                pool: Arc::clone(&row.pool),
            };
            match row.count {
                Some(_) => {
                    stocks.insert(node, s);
                }
                None => {
                    let f = s.carried(None);
                    if !f.is_empty() {
                        placed.insert(node, f);
                    }
                }
            }
        }
        // For every container no row names, in the facts or put down later. Nothing is written for one: its count reads
        // the entry's default until the first take.
        stocks.by_entry = by_entry(data, entries);
        Ok(World {
            stocks: Arc::new(stocks),
            placed,
            counts,
            words: Arc::new(words),
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reference is the library's, the field's and the row's: two fields of a row, or one field of two rows,
    /// never share one; the same three always give the same.
    #[test]
    fn a_reference_names_its_library_field_and_row() {
        let a = reference("books", "title", 0).unwrap();
        assert_eq!(a, reference("books", "title", 0).unwrap());
        assert_ne!(a, reference("books", "first_page", 0).unwrap());
        assert_ne!(a, reference("books", "title", 1).unwrap());
        assert_ne!(a, reference("garments", "title", 0).unwrap());
        assert_eq!(a.counter(), 1);
    }

    fn facts() -> Json {
        json::parse(
            r#"{"things": [
              {"id": "e_house", "name": "eden-house-1"},
              {"id": "e_a", "parent": "e_house", "slot": {"room": "living"}, "name": "living-shelf"},
              {"id": "e_b", "parent": "e_house", "slot": {"room": "stacks-2"}, "name": "big-case"},
              {"id": "e_c", "parent": "e_a", "slot": {"n": 1}, "name": "on-the-shelf"},
              {"id": "e_d", "name": "commons-reading-book"}
            ]}"#,
        )
        .unwrap()
    }

    /// A copy's room is its own room slot or its holder's; its building is its outermost holder's name.
    #[test]
    fn a_copy_reads_its_room_from_itself_or_its_holder() {
        let f = facts();
        let cs = copies(&f);
        let at = |id: &str| cs.iter().find(|c| c.id == id).unwrap();
        assert_eq!(
            (at("e_a").room, at("e_a").building),
            (Some("living"), Some("eden-house-1"))
        );
        assert_eq!(
            (at("e_c").room, at("e_c").building),
            (Some("living"), Some("eden-house-1"))
        );
        assert_eq!((at("e_d").room, at("e_d").building), (None, None));
        let row = |w: &str| json::parse(&format!(r#"{{"where": {w}}}"#)).unwrap();
        assert!(matches(
            &row(r#"{"room": ["stacks", "reading"]}"#),
            at("e_b")
        ));
        assert!(!matches(&row(r#"{"room": ["stacks"]}"#), at("e_a")));
        assert!(
            !matches(&row(r#"{"room": ["stacks"]}"#), at("e_d")),
            "no room matches no room row"
        );
        assert!(matches(&row(r#"{"name": ["commons-reading"]}"#), at("e_d")));
        assert!(matches(&row(r#"{"building": ["eden-house"]}"#), at("e_c")));
        assert!(matches(&row("{}"), at("e_d")));
    }

    /// A tiny world as the importer reads it: three bookcases and one placed book, in the open.
    const TINY: &str = r#"{
      "format": "souls/import-eden/1",
      "kinds": [
        {"ref": "core-bookcase@1", "hash": "aa", "name": "core:bookcase", "form": "point"},
        {"ref": "core-book@1", "hash": "bb", "name": "core:book", "form": "point"}
      ],
      "things": [
        {"id": "e_a", "def": "core-bookcase@1", "ref": "core-bookcase@1", "parent": null, "name": "stacks-a",
         "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000},
        {"id": "e_b", "def": "core-bookcase@1", "ref": "core-bookcase@1", "parent": null, "name": "stacks-b",
         "pose": [3000, 0, 0, 0], "world": [3000, 0, 0, 0], "scale_ppm": 1000000},
        {"id": "e_c", "def": "core-bookcase@1", "ref": "core-bookcase@1", "parent": null, "name": "kitchen-case",
         "pose": [6000, 0, 0, 0], "world": [6000, 0, 0, 0], "scale_ppm": 1000000},
        {"id": "e_d", "def": "core-book@1", "ref": "core-book@1", "parent": null, "name": "commons-reading-book",
         "pose": [9000, 0, 0, 0], "world": [9000, 0, 0, 0], "scale_ppm": 1000000}
      ],
      "doors": [],
      "places": [],
      "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA", "classes": "AAECAw=="}]},
      "bake": {"things": 4},
      "byRef": {"core-bookcase@1": 3, "core-book@1": 1}
    }"#;

    /// #4837: a world's stock from tiny facts and their import. Two bookcase rows (the first drawing only `story`
    /// books), a row naming a stock the entry lacks (left out, said), and a placed book. Each shelf's take yields the
    /// top of its own pile, the placed book carries its row, and every library row's words are kept by reference.
    #[test]
    fn a_world_stocks_its_shelves_and_its_placed_copy_from_its_rows() {
        let im = import_eden::load(TINY).expect("the tiny world imports");
        let entries = vec![
            (
                "eden:bookcase".to_owned(),
                json::parse(
                    r#"{"kind": "eden:bookcase", "state": {"books": {"n": 28}},
                        "stock": {"books": {"kind": "eden:book", "count": "books", "carries": ["title", "first_page"]}}}"#,
                )
                .unwrap(),
            ),
            (
                "eden:book".to_owned(),
                json::parse(
                    r#"{"kind": "eden:book", "state": {"title": {"n": 29}, "first_page": {"n": 30}}}"#,
                )
                .unwrap(),
            ),
        ];
        let books = json::parse(
            r#"{"library": "books", "books": [
              {"id": "b0", "title": "Zero", "first_page": "z", "tags": ["fact"]},
              {"id": "b1", "title": "One", "first_page": "o", "tags": ["story"]},
              {"id": "b2", "title": "Two", "first_page": "t", "tags": ["story"]},
              {"id": "b3", "title": "Three", "first_page": "h", "tags": ["story"]}
            ]}"#,
        )
        .unwrap();
        let stock = json::parse(
            r#"{"libraries": {"books": "library/books.json"}, "rows": [
              {"entry": "eden:bookcase", "stock": "books", "where": {"name": ["stacks"]}, "count": 2,
               "draw": {"library": "books", "tags": ["story"]}},
              {"entry": "eden:bookcase", "stock": "nope", "where": {}},
              {"entry": "eden:bookcase", "stock": "books", "where": {}, "count": 1, "draw": {"library": "books"}},
              {"entry": "eden:book", "where": {"name": ["commons-reading"]}, "draw": {"library": "books", "tags": ["fact"]}}
            ]}"#,
        )
        .unwrap();
        let data = Data {
            stock,
            libraries: BTreeMap::from([("books".to_owned(), books)]),
        };
        let w = World::of(
            &data,
            &json::parse(TINY).unwrap(),
            &im.nodes,
            &im.tree,
            &entries,
        )
        .expect("the stock");
        assert_eq!(w.notes, ["stock-row 1: eden:bookcase has no stock nope"]);
        let node = |id: &str| im.nodes[id];
        // The book's two fields as references to library row `row`.
        let row = |row: usize| {
            let r = |f: &str| {
                Value::Map(BTreeMap::from([(
                    REFERENCE,
                    reference("books", f, row).unwrap().to_value(),
                )]))
            };
            BTreeMap::from([(29, r("title")), (30, r("first_page"))])
        };
        assert_eq!(w.stocks.len(), 3, "three shelves stocked");
        // Row 0's pool is the story books (library rows 1, 2, 3); its copies hold two each, from 0 and from 2.
        let a = &w.stocks[&node("e_a")];
        assert_eq!(
            (a.kind.as_str(), a.count, a.start, a.offset),
            ("eden:book", 28, 2, 0)
        );
        assert_eq!(
            a.carried(None),
            row(2),
            "stacks-a: the top of pool[0..2] is library row 2"
        );
        assert_eq!(
            w.stocks[&node("e_b")].carried(None),
            row(1),
            "stacks-b: pool[2..4] wraps to row 1"
        );
        assert_eq!(
            w.stocks[&node("e_b")].carried(Some(1)),
            row(3),
            "one left: the bottom, row 3"
        );
        // The kitchen's case falls through the bad row to the row matching everything: every book, one on it.
        assert_eq!(w.stocks[&node("e_c")].carried(None), row(0));
        // The placed book is no container: it carries its own row (the one fact book), from the world's start.
        assert!(!w.stocks.contains_key(&node("e_d")));
        assert_eq!(w.placed.get(&node("e_d")), Some(&row(0)));
        // Every row's words by reference, its id and tags left out.
        assert_eq!(w.words.len(), 8);
        assert_eq!(
            w.words.get(&reference("books", "title", 2).unwrap()),
            Some(&b"Two".to_vec())
        );
        assert_eq!(
            w.words.get(&reference("books", "first_page", 0).unwrap()),
            Some(&b"z".to_vec())
        );
    }

    /// #6369: each stocked copy starts with its row's count, within its field's range, a row with no library and a
    /// row of 0 included; a row with no `count` writes none, and a placed copy is no container.
    #[test]
    fn each_stocked_copy_starts_with_its_rows_count() {
        let im = import_eden::load(TINY).expect("the tiny world imports");
        let entries = vec![(
            "eden:bookcase".to_owned(),
            json::parse(
                r#"{"kind": "eden:bookcase", "state": {"books": {"n": 28, "min": 0, "max": 50}},
                    "stock": {"books": {"kind": "eden:book", "count": "books"}}}"#,
            )
            .unwrap(),
        )];
        let stock = json::parse(
            r#"{"rows": [
              {"entry": "eden:bookcase", "stock": "books", "where": {"name": ["stacks-a"]}, "count": 0},
              {"entry": "eden:bookcase", "stock": "books", "where": {"name": ["stacks-b"]}, "count": 900},
              {"entry": "eden:bookcase", "stock": "books", "where": {}}
            ]}"#,
        )
        .unwrap();
        let data = Data {
            stock,
            libraries: BTreeMap::new(),
        };
        let w = World::of(
            &data,
            &json::parse(TINY).unwrap(),
            &im.nodes,
            &im.tree,
            &entries,
        )
        .expect("the stock");
        let node = |id: &str| im.nodes[id];
        assert!(
            w.stocks.values().all(|s| s.carried(None).is_empty()),
            "no library: nothing carried, as before"
        );
        assert!(w.stocks.by_entry.is_empty());
        assert_eq!(
            w.counts,
            BTreeMap::from([
                (node("e_a"), (28, Value::Uint(0))),
                (node("e_b"), (28, Value::Uint(50))),
            ]),
            "a row of 0 is written; one above the field's capacity is held to it; one with no count writes none"
        );
    }

    /// A world folder's kept copy reads back with `load`, its `library/` beside it, as a reseed passes it to `seed`.
    #[test]
    fn a_kept_stock_loads_from_its_folder() {
        let dir = std::env::temp_dir().join(format!("worldd-stock-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = Data {
            stock: json::parse(
                r#"{"libraries": {"books": "content/library/books.json"}, "rows": []}"#,
            )
            .unwrap(),
            libraries: BTreeMap::from([(
                "books".to_owned(),
                json::parse(r#"{"library": "books", "books": [{"id": "b0", "title": "Zero"}]}"#)
                    .unwrap(),
            )]),
        };
        data.keep(&dir).unwrap();
        let back = Data::load(&dir.join(FILE)).expect("the kept copy loads");
        assert_eq!(
            back.libraries["books"].to_json(),
            data.libraries["books"].to_json()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A bookcase that says what it draws from, and the book it yields.
    fn shelf_and_book() -> Vec<(String, Json)> {
        vec![
            (
                "eden:bookcase".to_owned(),
                json::parse(
                    r#"{"kind": "eden:bookcase", "state": {"books": {"n": 28, "default": 6}},
                        "stock": {"books": {"kind": "eden:book", "count": "books",
                          "carries": ["title", "first_page"], "draw": {"library": "books"}}}}"#,
                )
                .unwrap(),
            ),
            (
                "eden:book".to_owned(),
                json::parse(
                    r#"{"kind": "eden:book", "state": {"title": {"n": 29}, "first_page": {"n": 30}}}"#,
                )
                .unwrap(),
            ),
        ]
    }

    /// #11584: a world's folder with no stock file has the library this program brings and no row, and nothing is
    /// written into it; one that keeps a library of that name has its own.
    #[test]
    fn a_world_that_keeps_no_library_has_the_programs_own() {
        let dir = std::env::temp_dir().join(format!("worldd-stock-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let entries = shelf_and_book();
        let im = import_eden::load(TINY).expect("the tiny world imports");
        let built = || {
            let data = Data::read(&dir).expect("it reads").expect("some data");
            let facts = json::parse(TINY).unwrap();
            World::of(&data, &facts, &im.nodes, &im.tree, &entries).expect("the stock")
        };
        let w = built();
        assert!(w.stocks.is_empty() && w.placed.is_empty() && w.counts.is_empty());
        assert!(w.notes.is_empty());
        let own = json::parse(BOOKS).unwrap();
        let rows = own.get("books").and_then(Json::arr).unwrap().len();
        let pile = &w.stocks.by_entry["eden:bookcase"];
        assert_eq!(
            (pile.kind.as_str(), pile.count, pile.start, pile.pool.len()),
            ("eden:book", 28, 6, rows)
        );
        assert!(pile.pool.iter().all(|r| r.len() == 2), "every row has both");
        assert_eq!(w.words.len(), 2 * rows);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "none written");
        // A world with its own books of that name keeps them.
        Data {
            stock: json::parse(r#"{"libraries": {"books": "library/books.json"}, "rows": []}"#)
                .unwrap(),
            libraries: BTreeMap::from([(
                "books".to_owned(),
                json::parse(
                    r#"{"library": "books", "books": [{"id": "b0", "title": "Zero", "first_page": "z"}]}"#,
                )
                .unwrap(),
            )]),
        }
        .keep(&dir)
        .unwrap();
        let w = built();
        assert_eq!(w.stocks.by_entry["eden:bookcase"].pool.len(), 1);
        assert_eq!(w.words.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #11584: books added at the end of a library change nothing that is there: every reference given out opens the
    /// same words, and a container no row names has the same pile, wherever in the library it starts.
    #[test]
    fn books_added_later_change_no_reference_and_no_pile() {
        let entries = shelf_and_book();
        let im = import_eden::load(TINY).expect("the tiny world imports");
        let of = |text: &str| {
            let library = ("books".to_owned(), json::parse(text).unwrap());
            let data = Data {
                stock: Json::Obj(Vec::new()),
                libraries: BTreeMap::from([library]),
            };
            let facts = json::parse(TINY).unwrap();
            World::of(&data, &facts, &im.nodes, &im.tree, &entries).expect("the stock")
        };
        let end = BOOKS
            .trim_end()
            .strip_suffix("]\n}")
            .expect("the rows end the file");
        let more = format!(
            "{},\n{{\"id\": \"book:new\", \"title\": \"New\", \"first_page\": \"A page.\"}}]\n}}",
            end.trim_end()
        );
        let (now, later) = (of(BOOKS), of(&more));
        assert_eq!(later.words.len(), now.words.len() + 2);
        for (reference, words) in now.words.iter() {
            assert_eq!(later.words.get(reference), Some(words));
        }
        assert_eq!(later.stocks.by_entry, now.stocks.by_entry);
        for n in 1..2000 {
            let node = Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
            assert_eq!(
                later.stocks.pile(node, "eden:bookcase"),
                now.stocks.pile(node, "eden:bookcase")
            );
        }
    }
}
