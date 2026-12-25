//! Trial, never merged: this build's own reader on minutes that a later build wrote.
use replica::effects::Header;
use replica::encode::{Value, encode};
use replica::history::{Bundle, seek::state_at, timeline::Timeline};
use std::path::PathBuf;

fn number(v: &Value) -> i64 {
    match v {
        Value::Uint(n) => *n as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("a number"),
    }
}
fn sorted(v: &Value) -> Vec<u8> {
    let Value::Array(rows) = v else { panic!("tiles") };
    let mut rows = rows.clone();
    rows.sort_by_key(|r| match r {
        Value::Array(r) => (number(&r[0]), number(&r[1])),
        _ => panic!("a row"),
    });
    encode(&Value::Array(rows)).unwrap()
}

#[test]
fn the_minutes_read_as_the_ground_stood() {
    let dir = PathBuf::from(std::env::var("N54_KEEP").unwrap());
    let raw = std::fs::read(dir.join("header")).unwrap();
    let header = Header::read(&raw).unwrap();
    let files = |d: &str| {
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir.join(d)).unwrap().map(|f| f.unwrap().path()).collect();
        all.sort();
        all
    };
    let minutes: Vec<Bundle> = files("minutes").iter().map(|f| Bundle::read(&std::fs::read(f).unwrap()).expect("reads")).collect();
    let own = files("own");
    let mut same = 0;
    // Every tenth, its neighbours, the first and the last ones; forwards, then backwards.
    let some: Vec<usize> = (0..own.len()).filter(|n| n % 10 < 2 || *n > 197 || n % 25 == 6).collect();
    for n in some.iter().chain(some.iter().rev()) {
        let name = own[*n].file_name().unwrap().to_str().unwrap().to_owned();
        let at: i64 = name.split_once('-').unwrap().1.parse().unwrap();
        let b = minutes.iter().rev().find(|b| b.start <= at).unwrap();
        let state = state_at(b, &header, at + 1_000).expect("a state");
        let ground = state.nodes.values().find_map(|n| n.fields.get(&25)).expect("the ground");
        assert!(sorted(ground) == std::fs::read(&own[*n]).unwrap(), "after dig {n}: the ground differs");
        same += 1;
    }
    println!("BACK {same} moments read forwards and backwards, each the ground as it stood");
    let start = std::fs::read(&own[own.len() - 2]).unwrap();
    for b in &minutes {
        let t = Timeline::read(&raw, b.bytes(), &b.hash(), b.start, b.start + b.length).expect("the page's way");
        let whole = t.transitions.iter().filter(|t| t.nodes.values().any(|n| n.fields.contains_key(&25))).count();
        let first = t.initial.values().find_map(|n| n.fields.get(&25));
        println!("BACK the minute at {}: {} moments, {whole} tell the ground whole; at its start the ground is the last one dug: {:?}", b.start, t.transitions.len(), first.map(|g| sorted(g) == start));
    }
}
