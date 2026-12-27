// What Build's bar tells a creator to do, for a mouse and keys or for a finger.
const MOUSE = { place: 'click the ground', chosen: 'drag, arrow keys; [ ] turn', select: 'Click a thing, or a place, to select it.',
  name: 'Drag a box on the ground to name a place, or click a thing or a place to name it.' };
const FINGER: typeof MOUSE = { place: 'tap the ground', chosen: 'drag it, or turn it with the buttons', select: 'Tap a thing, or a place, to select it.',
  name: 'Drag a box on the ground to name a place, or tap a thing or a place to name it.' };
/** By the pointer this device has first; a page that can't say has a mouse. */
export const buildWords = (finger = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches) => (finger ? FINGER : MOUSE);
