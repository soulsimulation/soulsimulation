# A world you run: its own things, paces and rules

For a world on your own machine ([how to start one](../development.md#a-local-world)). A new kind of thing from the library,
how fast one walks, and small programs of yours that decide the weather, a walk's pace, or whether an act is allowed.

## Taking a library entry into a world you run

A world's kinds of things and activities are its own copies, in `entries/` in its folder (`<run>/world/entries/` under
`run.sh --dir <run>`), written when it was seeded. A world you run yourself takes one from the library
([`content/kinds`](../../content/kinds)), or a newer one of a kind it has, when you say so (a world made from a template
takes only kinds it does not have). Put the entry's file, and the `.wasm` file beside it if it names one, in a folder
of its own, then ask first what would change:

```sh
mkdir -p .local/one && cp content/kinds/seating/bench.json .local/one/
worldd entries plan --dir <run>/world --kinds .local/one    # changes nothing
worldd entries take --dir <run>/world --kinds .local/one
```

`worldd` is the program that serves the world: for `run.sh`, the one in the `V2_BIN` folder that
`node v2/tools/dev/engine-build.mjs --env` prints. The world may be running. `take` does what a release does for a hosted
world: it starts a copy of the world with the new entries, repeats the world's last acts there and checks that it
answers, then puts them in place in one step. The ones it had are kept in `entries.before/`; no command puts them
back.

**Then stop the world and start it again**: `kill -USR1 <run.sh's process>` does both. The world reads its entries
only when it starts. Its clients are given the new ones at once, so until the restart they may offer what the world
does not know yet, and it refuses that by name: placing a kind it did not have is `edit.kind-unknown`, and a form only
the new entry has is `form-unknown`. What it had before goes on working.

- `kept: entries.<name>: ...` names a change that the things already in the world might not fit; the world keeps its
  own entry of that kind and takes the rest.
- `refused: <name>: ...` names what stopped it. Nothing was taken: correct or leave out what it names and run it
  again. A big world that needs longer than two minutes to start is given it with `--start-within-s <seconds>`.
- If it is killed part way, the world has its old entries or the new ones, never some of each: run it again. Two at
  once on one world: the second is refused (`entries.busy`) and changes nothing.
- Another world, a copy of this one included, has the entry only when its own operator takes it. A world on a hosting
  machine is refused here: its entries come with its release.

## Paces of its own

A world you run yourself may have its own three paces, in metres a second:

```sh
worldd pace --dir <run>/world --walk 2.8 --jog 3.2 --run 4
worldd pace --dir <run>/world --clear                          # the engine's own again: 1.4, 2.5 and 4
```

They count from the world's next start (`kill -USR1 <run.sh's process>`). A walk is at least 0.7, a jog at least 0.4 faster
than the walk, a run no slower than the jog, and nothing goes faster than 4; the command says which of these a pace
breaks. Two or more who carry a load together walk at the engine's own pace in every world. The world writes its paces
on its root, so a fork of it keeps them, and its history says since when it had them. The page draws a body as jogging by
its speed, from about 2.3 on: with the walk of 2.8 above every walk looks like a jog, and a jog slower than that like a
walk. The page and the client do not tell a visitor yet that a world has paces of its own: keep them to a world you run
for yourself.

## A weather rule of its own

**From a wish to an add-on that runs**, in a world that stays (`run.sh --copy <template> --dir <folder>`) and is running:

```sh
<folder>/rule new morning-fog weather   # or pace, or act: begins that folder in v2/addons from the official example
#   change rule.rs, whose first lines say what it is asked and what it answers, and its test (days.json, paces.json or acts.json)
v2/addons/build.sh morning-fog          # makes morning_fog.wasm; needs rustup, no engine is built
<folder>/rule on morning-fog            # checks it, starts the world again, and says what it does now
```

That is all: the command's own source need not be read, nor the folder hidden from git. To give it to a friend, send the
`.wasm` file and say which of the three it is.

**When somebody sent you one,** `<folder>/rule look <file.wasm> <weather, pace or act>` says what it may decide, and
`rule on` refuses it once and names the command for after the owner's yes. Whoever works for the owner tells them what it
may decide and waits for the answer. "Please turn it on", said before they were told, is not that yes, and neither is a
program that was read and found good. Building its rule into one of your own is the same question: ask first.

A world you run yourself may have its weather from a small program of yours, a rule. `v2/addons/evening-rain` is one:
rain every evening from 18:00 to 20:00, clear otherwise.

```sh
<folder>/rule on evening-rain          # its name in v2/addons, its folder, or a .wasm file somebody gave you
<folder>/rule                          # used since when, or skipped since when and why; what comes next; the add-ons there are
<folder>/rule off                      # the engine's own again: weather, pace and acts
<folder>/rule look storm.wasm          # somebody else's: what it may do and will do, nothing switched on
```

A world that stays (`--dir <folder>`) has this command beside `soul` and `god`. `on` checks the rule first and sets nothing
when a check does not hold: it says which, and what to do. Then it starts the world again, waits until the world goes by the
rule, and says in one line what the weather is now and when it is next another. The engine asks the rule for that, by the
world's clock (`worldd addon --ahead`). A rule whose days hang on the world's seed is not guessed at. A creator's weather
goes before a rule while it lasts.

**To pass a rule on, send its `.wasm` file and say what it is for**: weather, pace or act. Another world needs no more.
Often the file alone does not tell; the command says so, and takes the word after the file (`rule on storm.wasm
weather`). A pack never carries a rule, for a pack holds no code. The file does not say who made it, so the command says
so before it switches one on, with all the rule may decide and its mark, letters and digits that you and whoever sent it
can compare. It is checked apart from your world first; one that does not pass is never run there.

By hand, and for a throwaway copy, it is `worldd addon --dir <run>/world --weather <file.wasm>`, `--state` or `--clear`. That
counts from the world's next start (`kill -USR1 <run.sh's process>`), and there from the moment the world had stopped: a
start runs through the time a world missed. Of your own rules, one begun with `rule new` is
switched on without a question while git does not have it; a folder copied by hand needs the owner's yes for each version.
A rule is called as its folder is, with `_` for `-`. It is a WebAssembly module of at most 1 MiB that imports nothing and
uses no floating-point numbers. The command tries it for every day of a year and says why it does not take one.

- The rule is asked for a day at a time and must answer a day the same way every time. It gets the date and the world's
  seed, and sees nothing else of the world, the network or your machine.
- It answers for the whole day, twelve times two hours, or leaves the whole day to the engine. "Fog until ten, and the rest of
  the day as ever" cannot be said: choose what the other hours have (`evening-rain` has them clear). A world goes by one
  weather rule at a time, so two wishes for the weather are one rule.
- It cannot stop the world. A day it fails on, by a crash or by taking too long, has the engine's own weather, and the
  world's log and `--state` say since when and why. A creator's weather still goes before it.
- The world writes on its root which rule it goes by and since when, so its history says so, and the page tells a visitor:
  the time panel has a line with the rule's name.
- A copy leaves the rule off: a fork, `run.sh --copy <file>` and `god import` alike. It has the engine's own weather, says
  which rule stayed behind, and has it again once you give it the rule with the command above. So a program somebody
  else wrote never starts by itself in your world.
- A world's whole folder is another matter: copied by hand or unpacked from an archive, it brings its `world.json` along,
  and with it the wish for the rule. Run `worldd addon --dir <the folder> --clear` first if you do not want that program.
- Only a server started with `worldd serve --addons`, as `run.sh` starts one, runs rules. The worlds on soul.game never do.

Others may want yours too: [an add-on is handed in](../../CONTRIBUTING.md#an-add-on-a-change-for-the-worlds-that-want-it) as
its folder and nothing else. It then has a `days.json` as well, some days and the weather you expect of them
(`{"2027-03-04": [0,0,0,0,0,0,0,0,0,2,0,0]}`, or `null` for a day it leaves to the engine, but one day at least with
weather of its own), and its `rule.rs` takes in no other file and nothing of the environment.
Once it is committed, `node v2/addons/check.mjs <folder> --worldd <path to worldd>` asks what the first check there will
ask, and says what the rule costs a world. When it finds nothing wrong, it ends with a text for the pull request.

## A pace rule of its own

Such a program may also say how fast a Soul goes on a walk. `v2/addons/rain-hurry` is one: 1.3 times as fast in the rain
and 1.6 times in a storm, unless the Soul carries something.

```sh
worldd addon --dir <run>/world --pace v2/addons/rain-hurry/rain_hurry.wasm
worldd addon --dir <run>/world --clear pace                    # the world's own pace again; the weather's rule stays
```

All that is said of a weather rule above holds for it, and a world may have one of each. What differs:

- It is asked each time an act of a Soul's starts with a walk: a walk, or going to the thing it uses. It gets the gait,
  the local date and time, the weather, where the body stands, how many things its hands hold, the body's number and the
  world's seed. The head of its `rule.rs` has them in order.
- It answers 0, the world's own pace, or 50 to 200 per cent of it. No walk goes below 0.7 or above 4 metres a second,
  whatever it answers. The answer holds until that act ends, also when the rain stops on the way.
- Who follows somebody keeps up with them, whatever pace that is. Only through a door does the world walk them after their
  leader, at its own jog; and it walks whoever gives way at its own pace. Two or more who carry a load together go at the
  engine's. A walk under way when the world stops goes on at the world's own pace.
- A walk it fails for goes at the world's own pace. `--state` keeps saying since when and why until the next start.
- Its own test is `paces.json`, a list of walks with the pace each gets: `[{"weather": "rain", "hands": 1, "pace": null}]`.
  A walk may name `gait`, `day`, `time`, `weather`, `x`, `y`, `z` (metres), `hands` and `body`; what it leaves out is a
  walk at noon on 1 January 2027 in clear weather, from the middle of the world, with free hands.
- The page and the client do not tell a visitor yet that a world has such a rule.

## A rule of its own that says no

Such a program may also be against an act. `v2/addons/one-each` is one: a Soul that holds something takes nothing more
into its hands, whether it reaches for it or somebody hands it over.

```sh
worldd addon --dir <run>/world --act v2/addons/one-each/one_each.wasm
worldd addon --dir <run>/world --clear act                     # the engine's own word alone again
```

What is said of a weather rule holds for it too, and a world may have one of each. What differs:

- "Nobody picks anything up" is one number, not a list of acts: the first it is given says how many things the act puts into
  the Soul's hands, for `take`, `pick_up`, a thing handed over (`accept`) and a game that hands out a cue alike.
- It keeps no memory: "not twice in an hour" cannot be said, "not between midnight and six" can.
- It is asked last, once the engine has nothing against the act: who may, what it needs, the reach. Of a thing handed over
  it is asked as soon as the offer is this Soul's to answer. So it can only add a no. What the engine refuses, no rule
  allows.
- It is asked for each act of a Soul's that a thing's entry describes (`take`, `sit`, `pour`, the body's own `pick_up`),
  for each beat of a part that repeats, a drummer's, and as `accept` when a Soul says yes to a thing somebody hands over.
- It is never asked of getting up, of a leave, or of putting down, putting into a thing's own place or letting go of
  what a Soul holds, so no rule keeps somebody in a seat or a part, or a thing in their hands. An act that uses the
  thing up is asked (a letter posted, a log on the fire, a book put back on the shelf), and so is one that takes one
  thing for another.
- Nor is it asked of what somebody in a vehicle does with it, `steer` above all, so nobody is kept out on the water.
- Nor of a walk, which opens a shut door or gate as ever, of what the world does by itself, or of two or more who lift
  a load together.
- It is told one act and one kind at a time, never a group of them, so a rule lists the kinds it means. One against
  boats goes by the boats' kinds and not by the act's name: into a canoe it is `ride`, into a sailboat `sail`.
- It gets how many things the act puts into the Soul's hands and how many they hold, the local date and time, the
  weather, where the body stands, the body's number and the world's seed; and as text the act, the kind and the id of the
  thing it is done to, the kind and the id of the thing whose act it is, and the id of what the body stands on. The head of
  its `rule.rs` has them in order. An apple is what the act is done to whether it is taken, picked up, taken out of a chest
  or handed over, so a rule about apples looks at that kind and not at the act's name.
- It answers 0, nothing against it, or 1 and its own words, of which the Soul hears 120 bytes: `rule-said-no: this
  world's own rule one_each says no: "One each: put down what you hold first."; next: choose another act, or ask again
  later`. They stand in quotes and on one line, and quotation marks, semicolons and a `next:` in them are changed, so
  they never read as the engine's. Say in them what would help: other people's agents read them.
- Where the engine looks for an act that leads on, it names none the rule is against as the next step. One it always names
  (`next: open`) it still names.
- An act it fails for goes on as the engine has it. `--state` keeps saying since when and why until the next start.
- Its own test is `acts.json`, a list of acts with the words each is refused with, or `null`: `[{"act": "take", "comes": 1,
  "hands": 1, "says": "One each, please."}]`. An act may name `act`, `kind`, `thing`, `of_kind`, `of_thing`, `on` and `comes`,
  and of the Soul what a walk may. With no `of_kind` the act is the thing's own.
- The page and the client do not tell a visitor yet that a world has such a rule.
