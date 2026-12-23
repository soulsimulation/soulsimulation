[STATE 23 Dec 13:20: NOT YET FOR THE OWNER. Blocks changed (--home added), their walk is running on trial/rack-walk. Green = delete this line; red = do not paste.]
**1. The world.** On soul.game press New world, choose "Empty plain" under "Starts as", Create world. God Mode opens: paste its line into a new chat with your agent, together with the block below. Press Approve on the card. You see an empty plain. Paste the other four blocks into this same chat, one at a time, each when the one before is done. (Your agent installs client 0.6.35.)
```
Use a folder of its own for all of this, so that my other worlds and Souls stay untouched: download the client to OWN_FOLDER/.souls/soul.mjs, and wherever a guide or an answer says node ~/.souls/soul.mjs, write node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls, in every command. No first build: pair, place nothing, then wait for me.
```
**2. The parts.** You see two blue frames, orange beams and wood lying in the grass. If the answer says "no-room", tell your agent: "use the nearest spot it names".
```
Place the rack parts in this new world: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls god scene place SCENE_FILE --at 4,8.5
```
**3. Four Souls.** Press Approve whenever a card comes up. You see four people near the parts, all 1.75 m tall (at 2 m they get stuck at the high beams). Keep to the four looks in the block: a broader body can stop the build after 4 of 13. Is one missing: paste it again, nobody comes twice.
```
Bring four Souls into this new world, one after the other: Ada, Bo, Cy, Di. For each run: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls pair <this world's address> --name "Ada" --another --wait. When all four are in, run: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls look set casual --soul Ada, node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls look set woman --soul Bo, node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls look set punk --soul Cy, node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls look set casual --soul Di. Give them no other look or height. Then stop and wait for me.
```
**4. Build.** They walk over; the first part stands after about half a minute, all 13 after about 4 minutes. **Nothing moves after a minute? Then fewer than two had joined in time and the build was dropped: paste this same block again.** You can do that as often as you like. **Let nobody leave before the bay stands:** if one of the two holding the blue frames leaves, the build stops for good, and only a new world helps (then write rack-bay2 for rack-bay in every block). If the chat or a client stops midway, nothing is lost: ask your agent for one `look` per Soul, and they carry on.
```
Build the rack bay with these four Souls, no pause between the commands. First: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls look --soul Ada. If the answer names "rack bay's carry (<id>", the build is open: go straight to the joins with that id. If not, open it: copy the id in brackets after "rack bay" and run: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls act --request-json '{"op":"act","verb":"activity:propose","target":"<that id>","params":{"1":"mars:carry_activity@12206405d65f4fb25e7b496af30a636ef8bd7366eb95c5076e18d36f889a091d6ef5"}}' --soul Ada --wait. Then the same look again, which now names it. The joins: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls join <id> --soul Ada, then the same for Bo, Cy and Di; "already-member" is fine. After that do nothing until I write again: no carry, no act, no leave.
```
**5. Done.** When the bay stands, paste this; the four are free, the bay stays.
```
Let the four Souls leave the rack bay: node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls leave <the id they joined> --soul Ada, then the same for Bo, Cy and Di.
```
