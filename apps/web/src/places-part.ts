// What the page needs once somebody looks for a place or flies to one: the names creators gave (Explore's list, a
// `?place=` link) and the clear view of a place or of what was double-clicked. Its own chunk (#9729): fetched when the
// world is drawn and the page is idle, or when first needed. Until it is in, LiveWorld lists the published places only
// and keeps the plain view.
export { namedCount, namedLocations, namedSignature, withNamed } from './named-locations.ts';
export { placeShot, thingFront } from './camera/place-shot.ts';
export { drawnSolidProbe } from './camera/place-probe.ts';
