// A finger of the kit's skeleton has four bones, the first of them in the palm, from the wrist to the knuckle. A source
// whose fingers have three begins at the knuckle: its 1, 2, 3 are the kit's 2, 3, 4 (#11301). The thumb has three in both.
const JOINT = /^(Index|Middle|Ring|Pinky)([123])([LR])$/;
/** The kit bone each of a source's bones rides on, for a source with these bones; any other bone keeps its name. */
export function fingerNames(bones) {
  const have = new Set(bones);
  return (name) => { const m = JOINT.exec(name); return m && !have.has(`${m[1]}4${m[3]}`) ? `${m[1]}${+m[2] + 1}${m[3]}` : name; };
}
