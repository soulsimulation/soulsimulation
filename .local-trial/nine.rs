//! #9806, a trial only: a Soul carries a cup to each of nine tables of the Mars campus and sets it on it.
use std::collections::BTreeMap;
use replica::encode::{Name, Value};
use replica::rules::json::{self, Value as Json};
use super::{Run, placed};

// The counter and the shelf come up more than once, so that they are walked to from several sides.
const NINE: [&str; 15] = ["coffee-counter", "study-table", "coffee-counter", "prep-table", "coffee-counter", "dry-goods-long-shelf", "tea-table", "coffee-counter", "dry-goods-long-shelf", "marzipan-desk-laptop", "coffee-counter", "tool-library-low-table", "sink-counter-lip-2", "dry-goods-long-shelf", "og-worktop"];

#[test]
#[ignore = "a trial: NINE_FACTS"]
fn tops_nine() {
    for facts in std::env::var("NINE_FACTS").unwrap().split(',') {
        println!("== {}", facts.rsplit('/').next().unwrap());
        let text = std::fs::read_to_string(facts).unwrap();
        let f = json::parse(&text).unwrap();
        let things = f.get("things").and_then(Json::arr).unwrap();
        let mut r = Run::of("nine", &text, "-6.0,-30.0");
        let (cup, two) = (r.id("e_8a30978b"), r.id("e_8228d55b"));
        for c in [cup, two] {
            r.a.done("eden:walk", c, BTreeMap::new());
            r.a.done("eden:take", c, BTreeMap::new());
        }
        for kind in NINE {
            let t = things.iter().find(|t| t.get("ref").and_then(Json::str).is_some_and(|x| x.starts_with(&format!("core-mars-{kind}@")))).unwrap();
            let id = r.id(t.get("id").and_then(Json::str).unwrap());
            let mut walk = r.a.act("eden:walk", Some(id), BTreeMap::new());
            for _ in 0..4 {
                let Err(e) = &walk else { break };
                println!("NINE {kind}: the walk: {e}");
                walk = r.a.act("eden:walk", Some(id), BTreeMap::new());
            }
            let here = walk.is_ok().then(|| super::last_end(&r.dir, &r.im.tree, r.me).at);
            for (n, c) in [cup, two].into_iter().enumerate() {
                let on = BTreeMap::from([(1, Value::Text(Name::new("place:on").unwrap())), (2, id.to_value())]);
                let set = r.a.act("hands:set-down", Some(c), on);
                let (parent, at) = placed(&r.dir, c);
                println!("NINE {} {kind}: walk {} to {here:?}, cup {}: {} on it {} at {} {} {} mm", t.get("ref").and_then(Json::str).unwrap(), walk.is_ok(), n + 1,
                    set.as_ref().map_or_else(|e| e.clone(), |_| "set".into()), parent == id, at.x / 1000, at.y / 1000, at.z / 1000);
            }
            for c in [cup, two] {
                if placed(&r.dir, c).0 != r.me {
                    r.a.done("eden:walk", c, BTreeMap::new());
                    r.a.done("eden:take", c, BTreeMap::new());
                }
            }
        }
    }
}
