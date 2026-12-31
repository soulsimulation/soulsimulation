# Little Martians world

Characters, ceramic scans, buildings and lore are by Vanessa Rosa (Little Martians), used with permission and not
covered by the repository licence (see [ASSETS.md](../../ASSETS.md)). The GLBs are media: fetch them with
`node tools/assets/pull.mjs`.

`characters/` lists the scanned ceramic heads: seven Souls' bodies and six kin, which are scenery (`manifest.json`). The two
clean procedural buildings and their footprint provenance live in `buildings/` ([BUILDINGS.md](buildings/BUILDINGS.md)). Their
generators use the source scans only as read-only references and textures; no source archive is copied here.

Run `python3 worlds/littlemartians/build-scene.py` from the repository to reproduce `scene.json` from the committed
footprints. It assembles the garden, seven rooms, two humanoid ground entries and five floater-only shafts. `world.json` holds
place customs and character descriptions. Worlds are made from `worlds/templates/littlemartians-garden.json` and
`littlemartians-two.json`.
