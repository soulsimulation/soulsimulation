# Bombay Beach: the Mars camp in its land

The template `worlds/templates/mars-bombay-beach.json` puts the camp of `mars-two`, unchanged, in the land round it. North
is −z, east is +x, metres, the camp at 0, 0.

| Place | From the camp | What is there |
| --- | --- | --- |
| Tyre ring | 200 m north-west | the oval ring of tyres |
| Camp Road | from the camp's west end | a dirt road, 1.5 km, to 1st Street |
| North Road | from the camp's west end | a dirt road, 0.8 km, past the tyre ring to Highway 111 |
| Bombay Beach | 1.9 km south-west | avenues A to H and Aisle of Palms, 1st to 5th Street, of old worn asphalt, 108 trailers, houses, shacks, caravans and roofless walls |
| The Drive-In | 1.8 km | Avenue E, below 3rd Street: 18 old wrecked cars and caravans in rows before a white wall, a long low house beside them |
| The Inn | 2.0 km | Avenue A at 1st Street, behind an open lot: a counter with stools, tables, a kitchen; a terrace, an old sign at the road, a mast |
| The Café | 1.8 km | 2nd Street: a counter and tables |
| The Beach, the Pier | 2.2 km | the shore of the Salton Sea, south of the town |
| Highway 111, the railway, the power line | 0.9 km north-west | side by side, from south-west to north-east |
| The Bushy Wash, the Green Basin | 1.0 to 2 km east | green strands of bushes that meet above the flats (whole size only) |

A bus's round is drawn as one closed way (`bus-round`), with stops at the camp, the inn, the beach and the café.
It is only a line: the camp road's or the street's own surface shows. An open bus drives it by itself, in that order from the camp: inn, beach, café and back. A round takes about a quarter of an hour.

A small train, an engine with two open wagons, goes there and back on the railway, 1.7 km, between two halts: one across
the highway from the top of Avenue A, and one where the rails come nearest to the camp. A track leads there from the tyre
ring.

By car the way to town is 3 km: North Road, Highway 111 south-west, and in by Avenue A. It is level, 8 m wide and more, and
crosses neither the railway nor the wash; the foot track to the camp's halt crosses the highway near (−540, −565).
`CAR_WAY` in the layout holds its middle line, and `tools/template-clear/car-way.test.mjs` sweeps a car along it.

## How it is made

- `tools/worlds/bombay-beach/layout.mjs` holds every number.
- `node tools/worlds/bombay-beach/plan.mjs <out.svg>` draws the plan from it.
- `node tools/worlds/bombay-beach/build.mjs` writes the template. `STAGE` in the layout picks its size: `whole` is 4 km
  square, `first` is 2.45 km square with the camp, the road and the town. `--stage` tries the other one.

Every thing in it is a thing of the core library, or of a kind this world makes from one of those: the roofless house and
three signs, whose words are part of their kind.

## Where the measurements come from

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), which is made available under the
Open Database License (ODbL). 24 features of one small extract gave the places of the streets, the highway, the railway
and the café, rounded to 5 m. The extract is not in the repository. Taking more from the map, or taking it again, can
bring the licence's share-alike rule with it: read it first.

Every house is invented, and so is where it stands. The power line's place, the camp road, the north road, the flats, the bus's round
and the train's halts with their paths are not from map data. The tyre ring, the middle strand of the wash and the shore are those of `mars-two`.

## Known

- Seen from about 3 km up, the pale flats still end in a faint straight edge at the east side of the first size, where the
  world's own ground meets the drawn land round it. From the ground and from 160 m up it doesn't show.
