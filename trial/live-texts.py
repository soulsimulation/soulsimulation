import json, pathlib, sys
at = pathlib.Path(sys.argv[1])
texts = {"t194": ["shared_meal"], "t154": ["hall_lecture", "screen_lecture", "dance_floor"], "t141": """cheer_together
dance_together group_chorus group_jumping_jacks group_jumps group_push_ups group_sit_ups group_yoga oral_story_circle
performer_acknowledgement petanque_piste sailboat stargaze_together stretch_together wave_together""".split()}
def kinds(folder):
    return {json.loads(f.read_text())["kind"]: f for f in (at / folder / "content/kinds").rglob("*.json")}
old = kinds("old")
for folder, names in texts.items():
    was = kinds(folder)
    for n in names:
        old["eden:" + n].write_text(was["eden:" + n].read_text())
        print(f"{n}: the text of {folder}")
