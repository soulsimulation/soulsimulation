**1. The world.** On soul.game press New world, choose "Empty plain" under "Starts as", Create world. God Mode opens: copy its line into a new chat with your agent and add "No first build, place nothing yet." Press Approve on the card. You see an empty plain. Paste the four blocks below into this same chat, one at a time, each when the one before is done. (The line installs client 0.6.35.)
**2. The parts.** You see two blue frames, orange beams and wood lying in the grass. If the answer says "no-room", tell your agent: "use the nearest spot it names".
```
Place the rack parts in the new world, in no other world of mine: node ~/.souls/soul.mjs god scene place SCENE_FILE --at 4,8.5 --creator c_<id> (<id> is what stands after "creator-" in the God Mode line I gave you first).
```
**3. Four Souls.** Press Approve whenever a card comes up. You see four people near the parts, all 1.75 m tall (at 2 m they get stuck at the high beams). Is one missing: paste it again, nobody comes twice.
```
Bring four Souls into the new world, one after the other: Ada, Bo, Cy, Di. For each run: node ~/.souls/soul.mjs pair <the new world's address> --name "Ada" --another --wait. If the answer is "name-here", another Soul on this computer has that name: leave that Soul alone, pair with "Ada2" (Bo2, Cy2, Di2) and write that name instead of the old one in every command from now on, also in those I paste later. When all four are in, run: node ~/.souls/soul.mjs look set casual --soul Ada, node ~/.souls/soul.mjs look set woman --soul Bo, node ~/.souls/soul.mjs look set punk --soul Cy, node ~/.souls/soul.mjs look set casual --soul Di. Give them no other look or height. Tell me the four names, then stop and wait for me.
```
**4. Build.** They walk over; the first part stands after about half a minute, all 13 after about 4 minutes. **Nothing moves after a minute? Then fewer than two had joined in time and the build was dropped: paste this same block again.** You can do that as often as you like.
```
Build the rack bay with the four new Souls, no pause between the commands. First: node ~/.souls/soul.mjs look --soul Ada. If the answer names "rack bay's carry (<id>", the build is open: go straight to the joins with that id. If not, open it: copy the id in brackets after "rack bay" and run: node ~/.souls/soul.mjs act --request-json '{"op":"act","verb":"activity:propose","target":"<that id>","params":{"1":"mars:carry_activity@12206405d65f4fb25e7b496af30a636ef8bd7366eb95c5076e18d36f889a091d6ef5"}}' --soul Ada --wait. Then the same look again, which now names it. The joins: node ~/.souls/soul.mjs join <id> --soul Ada, then the same for Bo, Cy and Di; "already-member" is fine. After that do nothing until I write again: no carry, no act, no leave.
```
**5. Done.** When the bay stands, paste this; the four are free, the bay stays. Let nobody leave earlier: the others can hang.
```
Let the four new Souls leave the rack bay: node ~/.souls/soul.mjs leave <the id they joined> --soul Ada, then the same for Bo, Cy and Di.
```
