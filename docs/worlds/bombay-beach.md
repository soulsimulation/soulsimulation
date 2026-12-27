# Bombay Beach: the Mars camp in its land

The template `worlds/templates/mars-bombay-beach.json` puts the camp of `mars-two`, unchanged, in the land round it. North
is −z, east is +x, metres, the camp at 0, 0.

| Place | From the camp | What is there |
| --- | --- | --- |
| Tyre ring | 200 m north-west | the oval ring of tyres |
| Camp Tracks | from the camp's west end | worn tracks over open ground, 1.5 km, to 1st Street: no road was built |
| North Tracks | from the camp's west end | worn tracks, 0.8 km, past the tyre ring to Highway 111 |
| Bombay Beach | 1.9 km south-west | avenues A to H and Aisle of Palms, 1st to 5th Street, of old worn asphalt, about 300 homes on lots: trailers, low houses, caravans and a few fallen walls, with sheds, cars, fences and heaps; two small dirt lanes behind the lots, First Lane and Second Lane |
| The Drive-In | 1.9 km | Avenue E, below 3rd Street: 18 old wrecked cars and caravans in rows before a white wall, a long low house beside them |
| The Inn | 2.0 km | Avenue A between 1st and 2nd Street, behind an open lot: a counter with stools, tables, a kitchen; a terrace, an old sign at the road |
| The Market | 2.1 km | Avenue A at 3rd Street: a low orange-red shop with a wide forecourt |
| The Welcome Sign | 2.0 km | a painted board under a small roof beside Avenue A, near the highway |
| The Community Hall and its park | 1.9 km | 3rd Street at Avenue C, round trees down the avenue |
| The Wall of Old Televisions | 1.7 km | 4th Street between Avenues G and H |
| The Little Theatre | 2.0 km | Avenue E below 4th Street, a small blue hall |
| The Camping Ground | 2.2 km | bare sand west of Avenue A below 3rd Street: caravans round a fire |
| The Church | 1.7 km | 4th Street at Avenue H, plain and white |
| The Fire House, the Mast | 2.0 km | 3rd Street near Avenue B; 2nd Street |
| The Veterans’ Hall | 1.4 km | north of 1st Street, long, low and white, with a flagpole |
| The Café | 1.8 km | 2nd Street: a counter and tables |
| The Beach, the Pier | 2.2 km | the shore of the Salton Sea, 380 m south of 5th Street, past a long low bank of earth; the pier stands between Avenues G and H |
| On the beach | 2.1 to 2.4 km | from the path at Avenue E down to the water: The Ribs, The Ring of Posts, The Tyre Tower, The Tin Sails, The Figures, a row of old stumps, and The Swing in the Sea: in the manner of what stands on that beach, none a copy of a real one |
| Highway 111, the railway, the power line | 0.9 km north-west | side by side, from south-west to north-east |
| The Bushy Wash, the Green Basin | 1.0 to 2 km east | green strands of bushes that meet above the flats (whole size only) |

A bus's round is drawn as one closed way (`bus-round`), with stops at the camp, the inn, the beach and the café.
It is only a line: the worn tracks or the street's own surface shows. An open bus goes along it while somebody sits at its wheel, in that order from the camp: inn, beach, café and back; with nobody there it stands at a stop. A round takes about a quarter of an hour.

A small train, an engine with two open wagons, goes there and back on the railway, 1.7 km, between two halts: one across
the highway from the top of Avenue A, and one where the rails come nearest to the camp. A track leads there from the tyre
ring.

By car the way to town is 3 km: the North Tracks, Highway 111 south-west, and in by Avenue A. It is level, 8 m wide and more, and
crosses neither the railway nor the wash; the foot track to the camp's halt crosses the highway near (−540, −565).
`CAR_WAY` in the layout holds its middle line, and `tools/template-clear/car-way.test.mjs` sweeps a car along it.

## How it is made

- `tools/worlds/bombay-beach/layout.mjs` holds the numbers of the land and the streets, `town.mjs` those of the town: how full each part
  of it is, what stands on a lot, the lanes, the named places. A rule fills the lots, the same way every time.
- `kinds.mjs` holds the town's own small kinds. They are lists of plain boxes, so that the page draws all of one colour together:
  a hundred trailers cost what one does. A new colour or front costs as much as the first; `LOOKS` in `build.mjs` keeps their number small.
- `node tools/worlds/bombay-beach/plan.mjs <out.svg>` draws the plan from it; with `--town` the town alone, lot by lot.
- `node tools/worlds/bombay-beach/build.mjs` writes the template. `STAGE` in the layout picks its size: `whole` is 4 km
  square, `first` is 2.45 km from west to east and 2.7 km from north to south, with the camp, the road, the town and its beach. `--stage` tries the other one.

Everything else is a thing of the core library, but for the signs, the mast, `low-scrub` and `soft-ground`, which `build.mjs` makes for this template.

- `soft-ground` is painted ground without an outline to be seen: it begins over `fade` metres, broken `streaks` run along its
  edge, and toward the sides in `whole` it does not fade, because it ends there under water or goes on as its other half.
  The page works all of it out a pixel at a time (`apps/web/src/gen-mesh/soft-ground.ts`), so a flat of a square kilometre is a few thousand triangles.
  Its other values are each 0 unless given: `lines` (old waterlines, `every` so many metres), `mosaic` (washes of crust and mud), `close` (cracks, grit and shells
  from a few steps away), `wet`, `tracks` (single tyre marks), `gravel` (small stones and no cracks, ending ragged: the lots, `YARDS` in `layout.mjs`, one outline for each row of blocks), and `web` with `way`: only what wheels and feet wore along a line, faint tracks that cross, part and fade.
- The sea is one: `far-land`'s `sea` gives the lake inside the world its colour and `murk` (1: nothing of its bed shows), and the
  panorama's `water` goes on in the same tone. `calm` makes it still, and near the shore, where one sees the bed, it takes the colour `shallow`.
- Every street, avenue and the highway is counted as a road for two: both halves free for a car, 1.6 m free beside both edges (`car-way.test.mjs`).

## Where the measurements come from

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), which is made available under the
Open Database License (ODbL). 24 features of one small extract gave the places of the streets, the highway, the railway
and the café, rounded to 5 m; a few more were only read to check the table below. The extract is not in the repository. Taking more from the map, or taking it again, can
bring the licence's share-alike rule with it: read it first.

How the lots and the small lanes lie, how full the parts of the town are (in round figures), where its named places stand (to some metres), what homes, yards and places look like, the shore's line, the bank and the pier, and single details such as
a row of trees, the palms and the lines of poles follow, by eye, what is seen from the air and from the town's streets. Nothing was traced, and no such picture is in the repository.

Every house is invented, and so is which lots are lived on. The power line's place, the camp road, the north road, the flats, the bus's round
and the train's halts with their paths are not from map data. The tyre ring and the middle strand of the wash are those of `mars-two`.

## Distances, real and here

| What | Real, m | Here, m | Where the real number comes from |
| --- | --- | --- | --- |
| Camp to the highway, the nearest way | 780 | 778 | the map; the camp's own place is the row below |
| Camp to the town's middle | 1,910 | 1,909 | the camp's place is ours: a picture from the air of 2020, whose own position the repository holds, falls at the west side of our tyre ring. Good to about 50 m |
| 1st Street to the highway, along Avenue A | 376 | 375 | the map |
| Highway to the railway at that turn-off | 46 to 50 | 48 | the map |
| Avenue A to Aisle of Palms | 795 | 795 | the map |
| 1st to 5th Street | 588 to 597 | 595 | the map |
| One avenue to the next | 100 | 100 | the map |
| 1st to 2nd, 2nd to 3rd, 3rd to 4th Street | 101, 97, 201 | 100, 100, 200 | the map; laid to 5 m |
| The inn from the corner of Avenue A and 1st Street | 83 | 78 | the map. 5 m: its lot has room for a terrace |
| The drive-in from the same corner | 465 | 463 | the map |
| The café from the same corner | 352 | 347 | the map |
| 5th Street to the water | 380 to 405 | 343 to 413 | read by eye from the air, to about 15 m. The map's own line lies 370 to 450 below the street |
| 5th Street to the bank | about 60 | 30 to 64 | read by eye |
| The bank's height | 3 to 4 | 1.1 | read by eye. Lower here on purpose: over the real one nobody in the town would see the sea |
| 5th Street to the pier's middle | 425 | 445 | read by eye |

## Known

- Seen from about 3 km up, the pale flats still end in a faint straight edge at the east side of the first size, where the
  world's own ground meets the drawn land round it. From the ground and from 160 m up it doesn't show.
