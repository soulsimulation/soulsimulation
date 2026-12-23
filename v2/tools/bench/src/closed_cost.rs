//! `cargo run -p bench --release --bin closed-cost -- <facts.json> [runs] [parts]`: #8939's measure of #8861's rule
//! on Eden, given its facts (`v2/tools/import-eden/export`). A fork of Eden's imported world is archived with a random
//! history of `parts` parts a second apart (`archive::changes`, default 2,000), whose things go in and out of Eden's
//! chests, `runs` times (default 5) with no closed kind and with Eden's closed kinds (those whose entry in
//! `content/kinds` keeps its contents from someone), the two in turn. Each run prints the archiver's time for the
//! history and its flush, and the bundles' count and stored bytes; the end prints each arm's median and range.

// A bench times on the wall clock (K7 allows tools to).
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use archive::changes::{Changes, base};
use archive::{Archiver, Shared};
use directoryd::directory::store::{Memory, Store};
use replica::encode::Name;
use replica::history::events::ClosedKinds;
use replica::views::Redactions;
use replica::world_model::plain;

/// The plain names of the kinds whose `closed` section keeps their contents from someone (not `everyone`).
fn closed_kinds() -> BTreeSet<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut out = BTreeSet::new();
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("content/kinds").flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("an entry");
            let Ok(entry) = replica::rules::json::parse(&text) else {
                continue;
            };
            let rule = entry
                .get("closed")
                .and_then(|c| c.get("audience"))
                .and_then(|a| a.get("rule"))
                .and_then(replica::rules::json::Value::str);
            let kind = entry.get("kind").and_then(replica::rules::json::Value::str);
            if let (Some(rule), Some(kind)) = (rule, kind)
                && rule != "everyone"
            {
                out.insert(kind.to_owned());
            }
        }
    }
    out
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let facts = std::fs::read_to_string(args.get(1).expect("the facts")).expect("the facts");
    let runs: usize = args.get(2).map_or(5, |a| a.parse().expect("runs"));
    let parts: u64 = args.get(3).map_or(2_000, |a| a.parse().expect("parts"));
    let load = || {
        let im = import_eden::load(&facts).expect("the facts load");
        let header = import_eden::header(im.nodes["world"], &im.rules).expect("a header");
        (header, im.tree)
    };
    let (header, tree) = load();
    let declared = closed_kinds();
    let closed: ClosedKinds = Arc::new(
        header
            .kinds
            .iter()
            .map(|k| plain(k.as_str()).to_owned())
            .filter(|k| declared.contains(k))
            .collect(),
    );
    let mut shut = 0usize;
    let state = tree.to_state();
    for n in state.nodes.values() {
        if closed.contains(plain(n.kind.as_str())) {
            shut += 1;
        }
    }
    let find = |prefix: &str| -> Name {
        header
            .kinds
            .iter()
            .find(|k| k.as_str().starts_with(prefix))
            .unwrap_or_else(|| panic!("a kind {prefix}"))
            .clone()
    };
    // The history's kinds: bodies, a thing, and Eden's chest, the container its things go in and out of.
    let body = (header.kinds.iter())
        .find(|k| k.as_str().starts_with("souls:body@"))
        .unwrap_or(&header.kinds[0])
        .clone();
    let kinds = vec![body, find("eden:cup@"), find("eden:chest@")];
    println!(
        "Eden: {} nodes, {} of {} closed kinds ({:?}); history of {parts} parts of {:?}",
        state.nodes.len(),
        shut,
        closed.len(),
        closed,
        kinds.iter().map(|k| plain(k.as_str())).collect::<Vec<_>>()
    );
    drop(state);
    let mut times = [Vec::new(), Vec::new()];
    let mut sizes = [Vec::new(), Vec::new()];
    for run in 1..=runs {
        for (arm, kept) in [ClosedKinds::default(), closed.clone()]
            .into_iter()
            .enumerate()
        {
            let (header, mut tree) = load();
            let base = base(&header, &mut tree).expect("a base");
            let mut history = Changes::new(run as u64, header.clone(), tree, kinds.clone());
            let made: Vec<Vec<u8>> = (0..parts).map(|_| history.next_part()).collect();
            let store = Arc::new(Memory::default());
            let mut a = Archiver::open_based_with_redactions(
                Shared(store.clone()),
                "worlds/eden/",
                &base,
                Redactions::default(),
                kept,
            )
            .expect("opens");
            let t = Instant::now();
            for (n, p) in made.into_iter().enumerate() {
                a.push(n as u64, p).expect("archives");
            }
            a.flush().expect("flushes");
            let took = t.elapsed().as_secs_f64();
            let (mut count, mut bytes) = (0usize, 0usize);
            for key in store.list("worlds/eden/bundles/").expect("lists") {
                if key.ends_with("/index") {
                    continue;
                }
                count += 1;
                bytes += store.get(&key).expect("get").map_or(0, |o| o.bytes.len());
            }
            let name = ["no closed kind", "Eden's closed kinds"][arm];
            println!(
                "run {run}, {name}: {took:.2} s, {count} bundles, {bytes} bytes stored ({:.1} KB a bundle)",
                bytes as f64 / count.max(1) as f64 / 1024.0
            );
            times[arm].push(took);
            sizes[arm].push(bytes as f64);
        }
    }
    for (arm, name) in ["no closed kind", "Eden's closed kinds"].iter().enumerate() {
        let t = &times[arm];
        println!(
            "{name}: median {:.2} s (range {:.2} to {:.2}), median {:.0} bytes of bundles",
            median(t.clone()),
            t.iter().copied().fold(f64::MAX, f64::min),
            t.iter().copied().fold(0.0, f64::max),
            median(sizes[arm].clone())
        );
    }
}
