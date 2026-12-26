//! `register-world`: puts an imported world (Eden, placed by `place-world.sh`) in the directory's list, in the store
//! the directory reads, and in the world-authority map (the 0.131 switch, #1960 B3). The rules:
//! [`directoryd::worlds::list::register`]. Runbook: v2/docs/runbook/install.md, "An imported world in the directory".
//!
//! ```text
//! register-world <name> --instance <placed instance> --creator <principal> [--label <text>] [--alias <name>]...
//!                [--env-file <file>]... [--authority <world-authority map>]
//! ```
//!
//! The store is the one `directoryd` picks from its environment: the bucket `DIRECTORY_STORE_URL` (or the
//! `DIRECTORY_STORE_*` settings) names, else the folder `DIRECTORYD_WORLD_STORE`. Each `--env-file` (`KEY=value`
//! lines, as the unit's `EnvironmentFile=`) is read over this process's environment, so the operator names the unit's
//! files. It prints which kind of store it wrote, never its address. Run as root on a folder store, it hands what it
//! made to the folder's owner, as the directory (user `souls`) must go on writing them. Exit 0 when the world is
//! registered (written or already there), 2 on a refusal, which names why and changes nothing.

use std::path::PathBuf;

use directoryd::directory::by_hand;
use directoryd::directory::store::{R, refuse};
use directoryd::worlds::list::register::{Imported, authorize, instance, principal, register};

const USAGE: &str = "register-world <name> --instance <placed instance> --creator <principal> [--label <text>] \
                     [--alias <name>]... [--env-file <file>]... [--authority <world-authority map>]";

fn run(args: &[String]) -> R<String> {
    let mut name = None;
    let (mut inst, mut creator, mut label, mut authority) = (None, None, None, None);
    let (mut aliases, mut files) = (Vec::new(), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or(());
        let got = match a.as_str() {
            "--instance" => value().map(|v| inst = Some(v)),
            "--creator" => value().map(|v| creator = Some(v)),
            "--label" => value().map(|v| label = Some(v)),
            "--alias" => value().map(|v| aliases.push(v)),
            "--env-file" => value().map(|v| files.push(v)),
            "--authority" => value().map(|v| authority = Some(PathBuf::from(v))),
            s if !s.starts_with('-') && name.is_none() => {
                name = Some(s.to_owned());
                Ok(())
            }
            _ => Err(()),
        };
        if got.is_err() {
            return refuse("usage", USAGE);
        }
    }
    let (Some(name), Some(inst), Some(creator)) = (name, inst, creator) else {
        return refuse("usage", USAGE);
    };
    if authority.is_none() && !aliases.is_empty() {
        return refuse("usage", "--alias goes with --authority");
    }
    let Some((lineage, zone)) = instance(&inst) else {
        return refuse(
            "instance-not-allowed",
            "<32 hex>-<32 hex>-<n>, as place-world.sh placed it",
        );
    };
    let Some(creator) = principal(&creator) else {
        return refuse("creator-not-allowed", "<32 hex>:<n> or <32 hex>-<n>");
    };
    let label = label.unwrap_or_else(|| {
        let mut c = name.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    });
    let imported = Imported {
        name: &name,
        label: &label,
        lineage,
        zone,
        creator,
        // The row's `made`, the directory's own clock reading (as a create's).
        now: directoryd::accounts::serve::now(),
    };
    let (store, folder, called) = by_hand::store(&by_hand::settings(&files)?)?;
    let done = register(&&*store, &imported);
    if let Some(root) = folder {
        let keys = [format!("world-name/{name}"), "world-list".to_owned()];
        by_hand::hand_over(&root, &keys)?;
    }
    let done = done?;
    let mut said = format!(
        "register-world: {name} (instance {}…, creator {}) in {called}: name record {}, list row {}",
        &inst[..12],
        directoryd::accounts::principal_text(creator),
        done.record,
        done.row
    );
    if let Some(path) = authority {
        let changed = authorize(&path, &name, &inst, creator, &aliases)?;
        said.push_str(&format!(
            "; authority map {}{}",
            if changed { "written" } else { "kept" },
            if aliases.is_empty() {
                String::new()
            } else {
                format!(" (aliases {})", aliases.join(", "))
            }
        ));
    }
    Ok(said)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(said) => println!("{said}"),
        Err(e) => {
            eprintln!("register-world: refused: {}: {}", e.name, e.detail);
            std::process::exit(2);
        }
    }
}
