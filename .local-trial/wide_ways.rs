//! Trial only (#9127): how many crossings of the exported Eden and Mars are wide enough for two standard bodies side by
//! side (1.36 m), where a thing in the middle of the one line leaves room beside it.
#![allow(clippy::all, clippy::disallowed_methods, dead_code)]
mod common;

use sim::links::Kind;
use std::collections::BTreeMap;

#[test]
#[ignore = "trial only"]
fn wide_ways() {
    for world in ["eden-2026", "mars-two"] {
        let path = format!("{}/../../../.local/import-eden/{world}.facts.json", env!("CARGO_MANIFEST_DIR"));
        let im = import_eden::load(&std::fs::read_to_string(path).unwrap()).unwrap();
        let (t, _) = common::town_reading(im, b"souls/wide-ways/1", false);
        let mut by: BTreeMap<String, [usize; 3]> = BTreeMap::new();
        for l in t.buildings.iter().flat_map(|b| &b.links) {
            let kind = match l.kind {
                Kind::Stairs | Kind::Ramp | Kind::Step => format!("{:?}", l.kind),
                _ => continue,
            };
            if l.blocked.is_some() || l.line.is_empty() {
                continue;
            }
            let span = l.ends.iter().flatten().map(|e| {
                let (x, z) = ((e.a.x - e.b.x) as f64, (e.a.z - e.b.z) as f64);
                (x * x + z * z).sqrt() as i64
            });
            let span = span.min().unwrap_or(0);
            let wide = if l.kind == Kind::Step { span } else { l.width };
            let n = by.entry(kind).or_default();
            n[0] += 1;
            n[1] += usize::from(wide >= 1_360_000);
            n[2] += usize::from(l.width >= 1_360_000);
        }
        for (kind, [all, wide, width]) in by {
            println!("WIDE {world} {kind}: {all} open, {wide} at least 1.36 m wide ({width} by their stated width)");
        }
    }
}
