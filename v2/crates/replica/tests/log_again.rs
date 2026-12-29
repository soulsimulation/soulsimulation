//! Trial, never merged (#8109): a kept world's log applied again, part by part. Each tick's state hash is compared with
//! the one the log holds, and before each part a copy of the tree takes it first, as the clock's looks ahead do.
//! LOG=<folder with header and the pieces' folders> cargo test -p replica --release --test log_again -- --ignored --nocapture
use replica::apply::Replica;
use replica::effects::{Part, read_id};
use replica::encode::{Value, decode, encode};
use replica::ids::{Hash, Id, Purpose};
use replica::pose::Pose;
use replica::world_model::Audience;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const BODIES: u64 = 4;
const STATE: u64 = 6;

fn state_hash(tree: &[(Audience, Hash)], bodies: &BTreeMap<Id, Pose>) -> Vec<u8> {
    let audience = |a: &Audience| match a {
        Audience::Everyone => Value::Map(BTreeMap::from([(1, Value::Uint(1))])),
        Audience::Of(id) => Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id.to_value())])),
    };
    let v = Value::Array(vec![
        Value::Array(
            tree.iter()
                .map(|(a, h)| Value::Array(vec![audience(a), Value::Bytes(h.to_bytes())]))
                .collect(),
        ),
        Value::Array(
            bodies
                .iter()
                .map(|(id, p)| Value::Array(vec![id.to_value(), p.to_value()]))
                .collect(),
        ),
    ]);
    let h = Hash::of(Purpose::Fixture, &encode(&v).unwrap()).to_bytes();
    h[h.len() - 32..].to_vec()
}

fn pieces(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            pieces(&p, out);
        } else if p.file_name().unwrap().to_str().unwrap().len() == 20 {
            out.push(p);
        }
    }
}

#[test]
#[ignore = "needs LOG"]
fn a_kept_log_gives_each_ticks_hash_again() {
    let dir = std::path::PathBuf::from(std::env::var("LOG").unwrap());
    let mut files = Vec::new();
    pieces(&dir, &mut files);
    files.sort_by_key(|p| p.file_name().unwrap().to_owned());
    let mut r = Replica::start(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    let mut poses: BTreeMap<Id, Pose> = BTreeMap::new();
    let (mut parts, mut held, mut same, mut other, mut looks, mut whole) = (0u64, 0, 0u64, 0u64, 0u64, 0u64);
    let mut kept: Option<(replica::tree::Tree, Vec<(Audience, Hash)>)> = None;
    let mut chain = vec![0u8; 34];
    let (mut copy, mut write, mut drops, mut live, mut hash) =
        (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut first_other = None;
    for f in &files {
        let b = std::fs::read(f).unwrap();
        let Value::Map(mut m) = decode(&b[..b.len() - 4]).unwrap().value else { panic!() };
        let Some(Value::Array(rs)) = m.remove(&4) else { panic!() };
        for rec in rs {
            let Value::Bytes(rec) = rec else { panic!() };
            let Ok(p) = Part::read(&rec) else { continue };
            parts += 1;
            if !p.effects.is_empty() {
                let t = Instant::now();
                let mut look = r.tree().frozen();
                copy += t.elapsed();
                let t = Instant::now();
                look.apply(r.header(), &p).unwrap();
                write += t.elapsed();
                looks += 1;
                if looks % 1000 == 0 {
                    // The copy written, the tree still what it was; and the copy of a thousand parts ago too.
                    let was = r.tree_for_seal().state_hashes().unwrap();
                    assert_eq!(r.tree().state_hashes_whole().unwrap(), was, "part {parts}");
                    if let Some((old, h)) = kept.take() {
                        assert_eq!(old.state_hashes_whole().unwrap(), h, "part {parts}: the old copy");
                    }
                    kept = Some((r.tree().frozen(), was));
                    whole += 1;
                }
                let ahead = (looks % 1000 == 0).then(|| look.state_hashes_whole().unwrap());
                let t = Instant::now();
                drop(look);
                drops += t.elapsed();
                let t = Instant::now();
                r.apply(&p).unwrap();
                live += t.elapsed();
                if let Some(h) = ahead {
                    assert_eq!(r.tree().state_hashes_whole().unwrap(), h, "part {parts}: the look");
                }
            }
            if let Some(Value::Array(rows)) = p.rest.get(&BODIES) {
                for row in rows {
                    let Value::Array(row) = row else { continue };
                    poses.insert(read_id(&row[0]).unwrap(), Pose::from_value(&row[1]).unwrap());
                }
            }
            let t = Instant::now();
            let tree = r.tree_for_seal().state_hashes().unwrap();
            hash += t.elapsed();
            for (_, h) in &tree {
                chain.extend(h.to_bytes());
            }
            chain = Hash::of(Purpose::Fixture, &chain).to_bytes().to_vec();
            if let Some(Value::Bytes(s)) = p.rest.get(&STATE) {
                held += 1;
                if *s == state_hash(&tree, &poses) {
                    same += 1;
                } else {
                    other += 1;
                    first_other.get_or_insert(parts);
                }
            }
        }
    }
    let us = |d: Duration, n: u64| d.as_secs_f64() * 1e6 / n.max(1) as f64;
    println!("parts {parts}, with effects {looks}, checked whole {whole}, bodies {}", poses.len());
    println!("each part's tree hash, chained: {}", chain.iter().map(|b| format!("{b:02x}")).collect::<String>());
    println!("ticks that hold a hash {held}: the same {same}, other {other} (first at part {first_other:?})");
    println!(
        "a look, us: copy {:.1}, write the part {:.1}, drop {:.1}; the tree itself: write {:.1}, hash {:.1}",
        us(copy, looks), us(write, looks), us(drops, looks), us(live, looks), us(hash, parts)
    );
}
