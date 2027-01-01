//! The site's switch for uploads (#2540, #12300). An operator pauses uploads for every world at once in the launcher
//! (`op.mjs set-site --uploads off`). A creator's upload never passes the launcher: the front door sends it straight to
//! the world's gateway. So the gateway asks the launcher, once for each upload and before it looks at the file, and
//! refuses with the launcher's own code, words and `retry-after`.
//!
//! `GATEWAYD_SITE` is the address of the launcher's `/__sim/healthz`, whose `site.uploads` is the switch. Unset (a world
//! on a developer's machine, or a unit file from before this), nobody is asked, uploads are taken as before, and the log
//! says so at start. Set, a switch that cannot be read never counts as on: the upload is refused [`UNREAD`], to be sent
//! again in a minute, and the log says why.

use std::time::Duration;

use replica::rules::json;

/// The code the launcher answers a paused upload with.
pub const PAUSED: &str = "site.uploads-paused";
/// The launcher's words for it (`SITE_PAUSED`, tools/world-launcher/launcher.mjs).
pub const WORDS: &str = "Uploads are paused on this site for now; everything else in the world works as usual. \
                         Nothing was stored. Try again in 10 minutes.";
/// When to try again, seconds.
pub const AFTER_S: u32 = 600;
/// The code of an upload refused because the switch could not be read, its words and its seconds.
pub const UNREAD: &str = "site.uploads-unread";
pub const UNREAD_WORDS: &str = "Whether uploads are paused on this site could not be read just now, so this one was \
                                not taken. Nothing was stored. Try again in a minute.";
pub const UNREAD_AFTER_S: u32 = 60;
/// How long the launcher has to answer, and the most of its answer that is read.
const WITHIN: Duration = Duration::from_secs(2);
const ANSWER_MOST: u64 = 64 * 1024;

/// Whether uploads are paused, asked of the launcher at `url` now; `Err` says why that could not be read. It blocks,
/// at most [`WITHIN`].
pub fn paused(url: &str) -> Result<bool, String> {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(WITHIN))
            .build(),
    );
    let text = agent
        .get(url)
        .call()
        .and_then(|mut r| {
            r.body_mut()
                .with_config()
                .limit(ANSWER_MOST)
                .read_to_string()
        })
        .map_err(|e| e.to_string())?;
    match json::parse(&text)?
        .get("site")
        .and_then(|s| s.get("uploads"))
    {
        Some(json::Value::Bool(on)) => Ok(!on),
        _ => Err("the answer has no site.uploads".to_owned()),
    }
}
