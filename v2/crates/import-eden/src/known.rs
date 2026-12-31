//! The kinds a release knows and no library offers (#11113): those a template of the release holds that have no Soul
//! Actions entry (`content/known-kinds.json`, made by `v2/tools/import-eden/export/known-kinds.ts`). A world made from such a template has
//! them from its start. Any other world knows them, and its creator may have one defined by its pin
//! (`replica::world_model::KIND_KNOWN`), so that what stands in the one can be brought into the other.

use crate::json::{self, Json};
use crate::{R, name_kind, s};
use replica::world_model::{KIND_KNOWN, KNOWN_SLOTS_MOST};

const LIST: &str = include_str!("../../../../content/known-kinds.json");

/// One known kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// Its full name, the same in every world: of a row's name, slots and hash alone.
    pub pin: String,
    pub slots: u64,
    /// Whether the page draws it by its name; one it does not is drawn by a look that comes with what brings it.
    pub drawn: bool,
    /// The versions the release has it in, each with its look's hash where a template brings that look.
    pub versions: String,
}

impl Known {
    /// Its line of a world's kinds text.
    pub fn line(&self) -> String {
        let by = if self.drawn { "page" } else { "file" };
        format!(
            "{KIND_KNOWN}{by} {} {} {}\n",
            self.pin, self.slots, self.versions
        )
    }
}

/// The kinds of the list, in its order.
pub fn known() -> R<Vec<Known>> {
    let list = json::parse(LIST)?;
    if s(&list, "format")? != "souls-known-kinds/1" {
        return Err("not a souls-known-kinds/1 file".into());
    }
    let rows = list.get("kinds").map(Json::arr).unwrap_or(&[]);
    rows.iter().map(row).collect()
}

/// `[name, hash, slots, "page" | "file", versions]`.
fn row(row: &Json) -> R<Known> {
    let bad = || {
        "a known kind is its name, its hash, its slots, what draws it and its versions".to_owned()
    };
    let [name, hash, slots, by, versions] = row.arr() else {
        return Err(bad());
    };
    let (Some(name), Some(hash), Some(by), Some(versions)) =
        (name.str(), hash.str(), by.str(), versions.str())
    else {
        return Err(bad());
    };
    let slots = slots
        .int()
        .and_then(|n| u64::try_from(n).ok())
        .filter(|n| *n <= KNOWN_SLOTS_MOST)
        .ok_or_else(bad)?;
    let each: Vec<String> = (1..=slots).map(|n| format!("{n}: [\"thing\"]")).collect();
    let line = format!(
        "{{1: \"{name}\", 2: \"thing\", 6: {{{}}}, 11: [\"thing\"], 19: \"{hash}\"}}",
        each.join(", ")
    );
    Ok(Known {
        pin: name_kind(&line)?.0,
        slots,
        drawn: by == "page",
        versions: versions.to_owned(),
    })
}
