//! What a served world's log holds.

use replica::effects::{Effect, Part};
use std::path::Path;

/// Every effect the world's log holds now.
pub fn effects(dir: &Path) -> Vec<Effect> {
    let bytes = std::fs::read(dir.join("log")).unwrap_or_default();
    let Ok(r) = sim::log::recover(&bytes) else {
        return Vec::new();
    };
    r.records
        .into_iter()
        .filter(|r| !sim::recorder::is_input(r))
        .filter_map(|r| Part::read(&r).ok())
        .flat_map(|p| p.effects)
        .collect()
}
