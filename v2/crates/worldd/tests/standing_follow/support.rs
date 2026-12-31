// Socket, seed and replay helpers adapted from edit_served.rs. Kept here so this standalone
// target does not register tests in another lane's edit_served target.
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::rules::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use worldd::answers;
use testkit::world_child;
use testkit::served::{Got, Hand, Seeded, Served, created_by, last_row, logged, pinned_activity, rest, seed_entries, serve_with, socket_end};

const M: i64 = 1_000_000;

fn body_of(w: &Seeded, soul: Id) -> Id {
    logged(w)
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| {
            let replica::effects::Body::Changes(changes) = &e.body else {
                return None;
            };
            changes.iter().find_map(|c| match &c.change {
                replica::effects::Change::Link { ty, ends, .. }
                    if ty.as_str() == "souls:body-of" && ends[1] == soul =>
                {
                    Some(ends[0])
                }
                _ => None,
            })
        })
        .expect("a recorded body link")
}
