//! `deploy archived <world>` (#7677): the word by which a release's move leaves a world as it is, in every state of its
//! row (#9924: a pending handover among them).
use directoryd::accounts::principal_text;
use directoryd::directory::store::{Store, When};
use directoryd::worlds::create::NameRecord;
use replica::encode::to_hex;
use replica::ids::{Id, Scope};
use supervisor::World;
use supervisor::folder::Folder;

#[test]
fn i9924_a_release_leaves_an_archived_world_and_a_pending_handover_as_they_are() {
    let root = std::env::temp_dir().join(format!("deploy-archived-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("fences")).unwrap();
    let world = World {
        lineage: [7; 16],
        zone: Id::new(Scope([8; 16]), 1).unwrap(),
    };
    let store = Folder::new(root.join("directory"));
    let (creator, next) = (
        Id::new(Scope([9; 16]), 0).unwrap(),
        principal_text(Id::new(Scope([10; 16]), 0).unwrap()),
    );
    let record = NameRecord {
        name: "garden".into(),
        lineage: world.lineage,
        zone: world.zone,
        creator,
        source: [1; 16],
    };
    let bytes = record.to_bytes().unwrap();
    store
        .put(&NameRecord::key("garden"), &bytes, When::Absent)
        .unwrap();
    let creator = principal_text(creator);
    let says = |more: &str| {
        let was = store.get("world-list").unwrap().map(|o| o.etag);
        let row = format!(
            r#"{{"worlds":[{{"name":"garden","lineage":"{}","zone":"{}","creator":"{creator}"{more}}}]}}"#,
            to_hex(&world.lineage),
            principal_text(world.zone)
        );
        let when = was.as_deref().map_or(When::Absent, When::Is);
        store.put("world-list", row.as_bytes(), when).unwrap();
        archived(&root, &world)
    };
    let hash = "a".repeat(64);
    let archive = |state: &str| {
        format!(
            r#","_archive":{{"state":"{state}","action":"archive","request":"{hash}","generation":1,"creator":"{creator}","creator_generation":0}}"#
        )
    };
    let pending = format!(
        r#","_handoff_pending":{{"hash":"{hash}","account":"recipient","creator":"{next}","from":"{creator}","generation":1}}"#
    );
    assert_eq!(says(""), "active");
    assert_eq!(says(&pending), "archived archive-handoff-pending");
    assert_eq!(says(&archive("archiving")), "archived world-archived");
    assert_eq!(says(&archive("archived")), "archived world-archived");
    assert_eq!(says(""), "active");
    // A store that does not answer: a file where its folder should be.
    std::fs::remove_dir_all(root.join("directory")).unwrap();
    std::fs::write(root.join("directory"), b"no folder").unwrap();
    assert_eq!(archived(&root, &world), "active");
    std::fs::remove_dir_all(&root).unwrap();
}

fn archived(root: &std::path::Path, world: &World) -> String {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_deploy"))
        .args(["archived", &world.name()])
        .env_clear()
        .env("WORLDS_ROOT", root)
        .env("SOULS_ARCHIVE_FENCES", root.join("fences"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(0), "{said}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
