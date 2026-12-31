//! Two parts that join: a ramp whose end sits in a post's seat, each carried by its grips.

use replica::rules::json::{self, Value as Json};

pub const RAMP: &str = r#"{
 "format":"souls-entry/1", "kind":"test:ramp", "owner":"thing",
 "state":{"hold_crew":{"n":28,"type":"int","unit":"count","default":2,"audience":{"rule":"everyone"}}},
 "links":{"joint":{"n":1,"from":"test:post","most":1,"most_per":1,"audience":{"rule":"everyone"}}},
 "points":{
   "end":{"role":"joint","connector":"end","mates":"seat","at_mm":[1000,600,0]},
   "back":{"role":"grip","at_mm":[-1000,0,0]},
   "front":{"role":"grip","at_mm":[1000,600,0]}
 },
 "geometry":{"bounds_mm":[2000,600,1000]}, "motion":{"how":"two_hands"}
}"#;

pub const POST: &str = r#"{
 "format":"souls-entry/1", "kind":"test:post", "owner":"thing",
 "state":{"hold_crew":{"n":28,"type":"int","unit":"count","default":2,"audience":{"rule":"everyone"}}},
 "points":{"seat":{"role":"joint","connector":"seat","mates":"end","at_mm":[0,600,0]},
 "back":{"role":"grip","at_mm":[-1000,0,0]},"front":{"role":"grip","at_mm":[1000,0,0]}},
 "geometry":{"bounds_mm":[2000,600,1000]},"motion":{"how":"two_hands"},
 "children":{"crew":{"kind":"test:crew","most":2}}
}"#;

pub fn entry(held: bool) -> Json {
    let mut e = json::parse(RAMP).unwrap();
    if held {
        let Json::Obj(fields) = &mut e else {
            unreachable!()
        };
        let (_, Json::Obj(g)) = fields.iter_mut().find(|(k, _)| k == "geometry").unwrap() else {
            unreachable!()
        };
        g.push((
            "held_mm".into(),
            Json::Arr([2100, 60, 120, 1000].map(Json::Int).to_vec()),
        ));
    }
    e
}
