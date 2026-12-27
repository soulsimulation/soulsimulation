//! A house of the library as a creator may say it (#11540): with nothing in its record but what a creator may write, so it
//! is built by its own `building` section and not by its name. The tower has three storeys, two winding flights and a
//! front door.
use replica::rules::json::{self, Value as J};

/// `o` with `key` as `v`.
pub fn with(o: &J, key: &str, v: J) -> J {
    let mut all = o.obj().expect("an object").to_vec();
    all.retain(|(k, _)| k != key);
    all.push((key.to_owned(), v));
    J::Obj(all)
}

/// `o` with none but the words `keep`.
fn only(o: &J, keep: &[&str]) -> J {
    let all = o.obj().expect("an object").iter();
    J::Obj(
        all.filter(|(k, _)| keep.contains(&k.as_str()))
            .cloned()
            .collect(),
    )
}

pub fn rows<'a>(o: &'a J, list: &str) -> &'a [J] {
    o.get(list).and_then(J::arr).unwrap_or(&[])
}

/// The library's tower, whole.
pub fn library() -> J {
    json::parse(include_str!(
        "../../../../../content/kinds/places/tower.json"
    ))
    .expect("JSON")
}

/// The house `entry` of the library as a creator's own `kind`, its doors open or shut.
pub fn own(entry: &J, kind: &str, open: bool) -> J {
    let b = entry.get("building").expect("its rooms");
    let list = |list: &str, row: &dyn Fn(&J) -> J| J::Arr(rows(b, list).iter().map(row).collect());
    let opening = |o: &J| {
        let ends: &[&str] = match o.get("kind").and_then(J::str) {
            Some("window") => &["sill", "inRoom"],
            _ => &["to"],
        };
        let all = [
            "id", "kind", "at", "yaw", "width", "height", "level", "from",
        ];
        only(o, &[&all[..], ends].concat())
    };
    let door = |d: &J| with(&only(d, &["opening", "pose"]), "open", J::Bool(open));
    let building = J::object([
        ("floors", list("floors", &J::clone)),
        ("rooms", list("rooms", &J::clone)),
        ("openings", list("openings", &opening)),
        ("stairs", list("stairs", &J::clone)),
        ("doors", list("doors", &door)),
    ]);
    let wall = |r: &J| J::Arr(r.arr().expect("a box")[..7].to_vec());
    let bounds = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
    let geometry = J::object([
        ("bounds_mm", bounds.expect("its bounds").clone()),
        ("solids_mm", list("solids", &wall)),
    ]);
    J::object([
        ("format", J::s("souls-entry/1")),
        ("kind", J::s(kind)),
        ("owner", J::s("thing")),
        ("geometry", geometry),
        ("text", entry.get("text").expect("its words").clone()),
        ("building", building),
    ])
}
