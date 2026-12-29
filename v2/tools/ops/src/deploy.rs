//! `deploy`: deploy and roll back one world on a machine running O1's units (Engine v2 O7, #2804). Runbook:
//! `v2/docs/runbook/deploy-and-roll-back.md`.
//!
//! ```text
//! deploy <world> <build hash> [--window-s 60] [--records 200] [--leave-asleep]
//! deploy <world> <build hash> --rehearse-only [--records 200]
//! deploy rollback <world> <to hash> --from <hash> [--leave-asleep] [--kinds <dir>] [--entries-within-s 300]
//! deploy pinned <world>
//! deploy archived <world>
//! deploy logged <world>
//! deploy reads <world> <build hash> --wrote <hash>[,<hash> ...]
//! deploy tiles <world> [--into-blocks | --into-one-piece | --remove-copy]
//! ```
//!
//! The release probe has its own unpaired operator identity (O18d #3575). It joins through K10/C3, commits an
//! ordinary description on its own body, and retires; it never drives a user's Soul. Its recovery receipt is
//! `$WORLDS_ROOT/deploys/<world>.probe`, protected by a stable sibling lock for the whole deployment. The machine's
//! folder is `$WORLDS_ROOT`; the directory is the object store the `DIRECTORY_STORE_*` variables name, or
//! `$WORLDS_ROOT/directory`. Prints the timeline and how it ended; exits 0 when the new build is kept, moved asleep, or
//! the rollback served, 1 otherwise. It holds the machine's step (`step.rs`) shared while it runs, and refuses
//! `deploy.gateway-upgrading` while the gateway is upgraded (O16, #2809).
//!
//! `--leave-asleep` (#6586; a release passes it for every world but its canary): a world asleep (its unit inactive,
//! last exit 75) is rehearsed, pinned and given the release's entries as any other, then neither restarted nor watched:
//! it ends `MovedAsleep`, and its next wake runs the new build. A rollback with it pins a sleeper back and starts
//! nothing. An awake world is restarted and watched as without it.
//!
//! A rollback puts back the entries the old build cannot read (#9512, `supervisor::deploy::Deploy::roll_back_with`):
//! `--kinds` is the library of the release that brought the old build, for a kind the world keeps no earlier entry
//! of, and `--entries-within-s` the longest that may take before the code goes back without it.
//!
//! A rollback killed between its pin and its restart is finished by the same command again: the world is pinned to
//! `<to hash>` already, and its folder says a rollback from `--from` was under way (`entries.rollback`). Any other
//! world not pinned to `--from` is refused `rollback.wrong-from`.
//!
//! `--rehearse-only` runs the deploy's first step and stops: the build on a scratch copy of the world
//! (`$WORLDS_ROOT/rehearsals/`), fed the recorded intents and probed by its own operator body there. It reads no pin,
//! restarts nothing, takes no step lock and writes only under `rehearsals/`; exits 0 when the rehearsal passes. It
//! says which kinds a creator made have words this build doesn't know (#11180), or `none`.
//!
//! `archived` prints the launch guard's verdict on the world (`supervisor::archive_guard`, as `supervisor launch` reads
//! it): `archived <why>` when its start would be refused (its archive fence is set, or its directory row is archiving
//! or archived), else `active`. A release's move leaves such a world as it is (#7677): the row changes before the
//! host's archive runs, so a failed archive leaves a world serving with no fence that no restart can bring back.
//!
//! `logged` prints what a stopped world's log holds (`logged.rs`), and `reads` whether a build reads every schema the
//! named builds write and every format they keep this world in (`rollback_check`, the rollback's own rule): `reads`, or
//! `refused: rollback.schema-unread: ...` or `refused: rollback.kept-unread: ...` and exit 1. An archive's restore asks
//! both (`archive-world.mjs`, #9704), and gives either refusal under the name `rollback.schema-unread`, the line whole
//! in its detail. Neither reads the directory.
//!
//! `tiles` (#10197, `supervisor::tiles`) says how the world keeps its tiles, and only reads. `--into-blocks` turns one made
//! before they were kept in blocks: the build it is pinned to does it on a scratch copy, then the world is asked and
//! restarted once, and watched as a deploy's. It says before and after which builds read the world and what the way back
//! costs. `--into-one-piece` is that way: it turns the world back, and a rollback to a build from before is allowed again.
//! `--remove-copy` takes away the copy the first turn left, and says what went.
// Operations, not the engine: the rollback's timeline is wall-clock time (the wall-clock rule, K7).
#![allow(clippy::disallowed_methods)]

mod logged;
mod step;

use std::path::PathBuf;
use std::time::Duration;

use directoryd::directory::s3::S3;
use directoryd::directory::store::Store;
use replica::encode::from_hex;
use supervisor::deploy::{
    Back, Canary, Deploy, Ended, Probe, Systemd, Timeline, as_kept, log_path, rollback_check,
    schemas, state_path,
};
use supervisor::folder::Folder;
use supervisor::tiles::Form;
use supervisor::{World, build_path};

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("deploy: {msg}");
    std::process::exit(2)
}

fn print(tl: &Timeline) {
    for (ms, what) in &tl.0 {
        println!("{ms:>7} ms  {what}");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |n: &str| a.iter().position(|x| x == n).and_then(|k| a.get(k + 1));
    let rollback = a.get(1).map(String::as_str) == Some("rollback");
    let pinned = a.get(1).map(String::as_str) == Some("pinned");
    let archived = a.get(1).map(String::as_str) == Some("archived");
    let logged = a.get(1).map(String::as_str) == Some("logged");
    let reads = a.get(1).map(String::as_str) == Some("reads");
    let tiles = a.get(1).map(String::as_str) == Some("tiles");
    let at = match rollback || pinned || archived || logged || reads || tiles {
        true => 2,
        false => 1,
    };
    let world = World::parse(a.get(at).unwrap_or_else(|| fail("no world named")))
        .unwrap_or_else(|e| fail(e));
    let root = std::env::var_os("WORLDS_ROOT")
        .map_or_else(|| PathBuf::from("/var/lib/souls/worlds"), PathBuf::from);
    if logged {
        let log = log_path(&state_path(&root, &world));
        let found = logged::logged(&log).unwrap_or_else(|e| fail(e));
        println!("{}", found.json());
        return;
    }
    let asked = |n: &str| tiles && a.iter().any(|x| x == n);
    let remove_copy = asked("--remove-copy");
    let into = match (asked("--into-blocks"), asked("--into-one-piece")) {
        (true, false) => Some(Form::Blocks),
        (false, true) => Some(Form::OnePiece),
        (true, true) => fail("into blocks or into one piece, not both"),
        (false, false) => None,
    };
    if tiles && into.is_none() && !remove_copy {
        match supervisor::tiles::tell(&state_path(&root, &world)) {
            Ok(said) => println!("{}", said.join("\n")),
            Err(e) => fail(e),
        }
        return;
    }
    if reads {
        let hash = |h: &str| from_hex(h).unwrap_or_else(|e| fail(e));
        let of = |h: &str| schemas(&build_path(&root, &hash(h))).unwrap_or_else(|e| fail(e));
        let own = of(a.get(at + 1).unwrap_or_else(|| fail("no build named")));
        let wrote = get("--wrote").unwrap_or_else(|| fail("no --wrote builds"));
        let state = state_path(&root, &world);
        for build in wrote.split(',') {
            if let Err(why) = rollback_check(&own, &as_kept(of(build), &own, &state), true) {
                println!("refused: {why}");
                std::process::exit(1)
            }
        }
        println!("reads");
        return;
    }
    let s3;
    let folder;
    let store: &dyn Store = match S3::from_env() {
        Some(Ok(s)) => {
            s3 = s;
            &s3
        }
        Some(Err(e)) => fail(format!("{}: {}", e.name, e.detail)),
        None => {
            folder = Folder::new(root.join("directory"));
            &folder
        }
    };
    // The world's own objects under the store generation its folder names (#4954), as its launcher reads them.
    let label = supervisor::generation(&supervisor::world_folder(&root, &world))
        .unwrap_or_else(|e| fail(e));
    let placed = supervisor::bucket::Generation::new(store, world, label.as_deref());
    let store: &dyn Store = &placed;
    // The build the world is pinned to, which a deploy leaves and `--from` must name (the runbook's wrappers).
    if pinned {
        let (b, _) = supervisor::pin(store, &root, &world).unwrap_or_else(|e| fail(e));
        println!("{}", replica::encode::to_hex(&b));
        return;
    }
    if archived {
        match supervisor::archive_guard(store, &supervisor::archive_fences(), &world) {
            Ok(()) => println!("active"),
            Err(why) => println!("archived {why}"),
        }
        return;
    }
    let build = match tiles {
        // The one it runs.
        true => supervisor::pin(store, &root, &world).map_or_else(|e| fail(e), |(b, _)| b),
        false => from_hex(a.get(at + 1).unwrap_or_else(|| fail("no build named")))
            .unwrap_or_else(|e| fail(e)),
    };
    let limits = std::fs::read_to_string(format!(
        "/etc/systemd/system/worldd@{}.service.d/limits.conf",
        world.name()
    ))
    .ok();
    let num = |n: &str, d: u64| get(n).map_or(d, |v| v.parse().unwrap_or_else(|_| fail(n)));
    let rehearse_only = a.iter().any(|x| x == "--rehearse-only");
    // Never in the same step as the gateway's upgrade. A rehearsal alone touches neither, so it takes no step.
    let _step = (!rehearse_only).then(|| {
        step::deploying(&root).unwrap_or_else(|e| {
            println!("refused: {e}");
            std::process::exit(1)
        })
    });
    // O18d: no user pairing or profile. A stable per-world probe lock also serializes interrupted-watch recovery.
    // A rehearsal alone probes with its own body in the scratch copy; its lock stays under `rehearsals/`.
    let receipts = root.join(if rehearse_only {
        "rehearsals"
    } else {
        "deploys"
    });
    let mut probe = Probe::operator(&receipts.join(format!("{}.probe", world.name())))
        .unwrap_or_else(|e| fail(e));
    let d = Deploy {
        store,
        root: &root,
        world,
        canary: Canary {
            window: Duration::from_secs(num("--window-s", 60)),
            // A real world loads its facts and replays its log (O18b, #3498): the world's own bound from its limits
            // drop-in (world-limits.json, Eden's 600 s), else START_WITHIN, 120 s: a slow store's start (R17).
            start_within: supervisor::deploy::start_within(limits.as_deref()),
            answer_within: Duration::from_secs(2),
            every: Duration::from_millis(500),
        },
        window: num("--records", 200) as usize,
        leave_asleep: a.iter().any(|x| x == "--leave-asleep"),
    };
    if rehearse_only {
        let t0 = std::time::Instant::now();
        match d.rehearse(&build, &mut probe) {
            Ok(r) => {
                println!(
                    "{:>7} ms  rehearsed on {} (removed since): {} records copied, {} recorded intents fed, {} named \
                     ends{} ({} receipts, refused {:?}); served log kept: {}",
                    t0.elapsed().as_millis(),
                    r.scratch.display(),
                    r.copied,
                    r.fed,
                    r.ended,
                    r.still_going(),
                    r.receipts,
                    r.refused,
                    r.served_kept
                );
                println!(
                    "kinds with words this build doesn't know: {}",
                    r.newer_words.as_deref().unwrap_or("none")
                );
                println!("Rehearsed");
            }
            Err(why) => {
                println!(
                    "{:>7} ms  rehearsal failed: {why}",
                    t0.elapsed().as_millis()
                );
                println!("NotRehearsed {{ why: {why:?} }}");
                std::process::exit(1)
            }
        }
        return;
    }
    let mut unit = Systemd::new(world.name());
    if tiles {
        let t0 = std::time::Instant::now();
        let r = if let Some(into) = into {
            let memory = supervisor::tiles::memory_max(limits.as_deref());
            // Said as it happens: what is read before the world is asked must be there to read.
            let mut note = |s: String| println!("{:>7} ms  {s}", t0.elapsed().as_millis());
            d.turn(into, &build, memory, &mut unit, &mut probe, &mut note)
        } else {
            supervisor::tiles::remove_copy(&state_path(&root, &world))
        };
        match r {
            Ok(said) => println!("{said}"),
            Err(why) => {
                println!("refused: {why}");
                std::process::exit(1)
            }
        }
        return;
    }
    if rollback {
        let from = from_hex(get("--from").unwrap_or_else(|| fail("no --from build")))
            .unwrap_or_else(|e| fail(e));
        // Only the live build is taken back (O18, #2811): the world's pin must be `--from`.
        let live = supervisor::pin(store, &root, &world).map_or_else(|e| fail(e), |(b, _)| b);
        if live != from {
            // A rollback between these two builds that was killed after its pin is finished (#9512).
            let (mut tl, t0) = (Timeline::default(), std::time::Instant::now());
            let mut note = |s: String| tl.0.push((t0.elapsed().as_millis(), s));
            let finished = match live == build {
                true => d.finish_roll_back(&build, &from, &mut unit, &mut probe, &mut note),
                false => None,
            };
            if let Some(r) = finished {
                print(&tl);
                match r {
                    Ok(()) => println!("rolled back"),
                    Err(e) => {
                        println!("refused: {e}");
                        std::process::exit(1)
                    }
                }
                return;
            }
            let live = replica::encode::to_hex(&live);
            println!("refused: rollback.wrong-from: the world is pinned to {live}, not --from");
            std::process::exit(1)
        }
        // Whether the build being left wrote anything is not known here: assume it did, so the schemas are compared.
        let mut tl = Timeline::default();
        let t0 = std::time::Instant::now();
        let kinds = get("--kinds").map(PathBuf::from);
        let back = Back {
            kinds: kinds.as_deref(),
            within: Duration::from_secs(num("--entries-within-s", 300)),
        };
        let mut note = |s: String| tl.0.push((t0.elapsed().as_millis(), s));
        let r = d.roll_back_with(
            &build,
            &from,
            true,
            Some(back),
            &mut unit,
            &mut probe,
            &mut note,
        );
        print(&tl);
        match r {
            Ok(()) => println!("rolled back"),
            Err(e) => {
                println!("refused: {e}");
                std::process::exit(1)
            }
        }
        return;
    }
    let (ended, tl, _) = d.run(&build, &mut unit, &mut probe);
    print(&tl);
    println!("{ended:?}");
    std::process::exit(i32::from(!matches!(
        ended,
        Ended::Kept | Ended::MovedAsleep
    )));
}
