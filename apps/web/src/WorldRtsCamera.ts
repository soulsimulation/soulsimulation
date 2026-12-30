import * as THREE from 'three';
import type { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import type { WorldCameraMode } from './WorldBroadcast.ts';
import { editableEvent,manualCameraKeys,manualDirection,manualGear,manualTurn,MANUAL_FAR_LIMIT } from './WorldNavigation.ts';
import { CameraGlide,GEARS,HeightSpeed,IndoorFloor,KEY_EASE,SPEED_TOP_HEIGHT,moveWish,type ColumnRay } from './WorldCameraSpeed.ts';
import { cameraGround, CAMERA_GROUND_MARGIN } from './WorldCameraGround.ts';
import { WorldVisibilityInstances } from './WorldVisibilityInstances.ts';
import { along, choosing, flightSeconds, landing, viewAlong, wayThere, type Body, type Click, type Landing, type LandingWorld } from './camera/landing.ts';
import { PAGE_LENS } from './camera/free-lens.ts';
import type { Way } from './camera/enter-building.ts';
import { retryImport } from './retry-import.ts';
import type { MapNode } from './camera/space-map/inputs.ts';
import type { V3 } from './camera/place-shot.ts';

/** One manual camera: default drag orbits, RMB looks in place, WASD moves horizontally (faster the higher the eye),
 * arrows rotate the head, Q/E (or F/R) lower/raise, Shift boosts and Alt gives precision (speeds, start and stop: WorldCameraSpeed.ts).
 * #10949, what you press is what you turn round: the point under a press (or a tap) is the pivot at once, and neither the eye nor
 * the view moves; a drag turns the eye round it and keeps it at its place on the screen, horizon level. C1: the wheel zooms
 * toward/away from the first thing under the cursor, which becomes the pivot, without turning the view (stopping NEAR_LIMIT
 * before it and at the ground, never re-tilting), out to the edge of the map; B2: arrows and right-drag turn the head over the
 * fixed pivot (LOOK_MODEL); Home/H shows everything. B2a: the pivot (what the ring shows, what orbit and zoom turn around) is this module's own state;
 * controls.target is kept equal to it, and an outside re-frame of controls.target is adopted as the new pivot.
 * Deliberate movement takes over from Follow/Broadcast at the same eye and gaze.
 * Orbit gestures in Follow keep the tracked Soul centred. Presentation only. */
export type RtsOptions = {
  controls: () => OrbitControls;
  mode: () => WorldCameraMode;
  /** Switch to "your camera" (Broadcast/Follow off). */
  takeOver: () => void;
  scene: () => THREE.Object3D;
  /** Pickable roots for double-click (bodies, scenery); first visible hit wins. */
  pickRoots: () => readonly THREE.Object3D[];
  /** Whether the user is in "your camera" with this module in charge (not Free, not Advanced). */
  enabled?: () => boolean;
  /** #12052: Broadcast goes on after it was left to show something. */
  resume?: () => void;
  /** #893: a flyTo glide (double-click, double-tap, ground tap) reached its point. */
  arrived?: () => void;
  /** #10950: the Soul or the thing under the pointer: a thing's middle, half its diagonal and the side one stands to use it. */
  focusAt?:(x:number,y:number)=>{soul:Body}|{center:V3;radius:number;front:V3|null;/** Its node. */node?:string|null}|null;
  /** #10951: the world's nodes, whose rooms a double click on a building leads into; null or absent: only what is drawn counts. */
  nodes?:()=>ReadonlyMap<string,MapNode>|null;
  /** #10950: what a landing never stands in or behind (the drawn solids; absent: what a click can hit), the Souls, and whether motion is reduced. */
  solids?:()=>readonly THREE.Object3D[];
  bodies?:()=>readonly Body[];
  reducedMotion?:()=>boolean;
  /** C1: the world's ground rectangle [x0, z0, x1, z1] (far zoom limit, pivot bounds); null when unknown. */
  extent?: () => readonly [number, number, number, number] | null;
  /** #10724: what stands above and below a point, for the ray that tells an upstairs room; absent: only the land counts. */
  columnAt?: (x: number, z: number) => readonly THREE.Object3D[];
  /** C1: Home or H: back to the overview ("see everything"). */
  home?: () => void;
};
const FLY_SECONDS = .8, MARKER_SECONDS = .9;
/** #10950: a landing whose way crosses a solid: this long to dark, then the light comes back. */
const DIP_SECONDS = .36, DIP_DARK = .12;
/** #10951: on the way into a building the eye first goes on toward what was clicked, this long and to this far before it, and the dark falls over the last DIP_DARK of it. */
const APPROACH_SECONDS = .5, APPROACH_STOP = 1.5;
/** #10951: the way into buildings, a piece of its own: the page asks for it in quiet time once the world stands. Until it is there a
 *  double click lands before a house as before any thing. */
let inside:typeof import('./camera/enter-building.ts')|null=null,insideLoad:Promise<unknown>|null=null;
export const loadInside=()=>insideLoad??=retryImport('Way into buildings',()=>import('./camera/enter-building.ts')).then(m=>{inside=m;},()=>{insideLoad=null;});
/** #10951: so long before the eye is in a door it looks once more whether that is still open. */
const LAST_LOOK = .18;
/** #12052: seconds Broadcast shows a new thing, and after which a view moved by hand is no longer held for its viewer. */
const SHOWN = 6, HAND = 10;
/** #10950: a frame's share for choosing a landing (ms), the frames it waits for large models' triangle cells, and the time after which the best so far is taken (ms). */
const CHOOSE_MS = 8, CHOOSE_FRAMES = 60, CHOOSE_LIMIT = 1500;
/** C1 zoom. One wheel notch (100 px) moves the eye ZOOM_PER_PIXEL*100 ≈ 12% of the way toward (or away from) the point
 * under the cursor, eased over ~ZOOM_EASE s; a trackpad pinch (ctrl+wheel) counts 10x per pixel like OrbitControls. */
export const ZOOM_PER_PIXEL = .0012, ZOOM_EASE = .08;
/** C1: the nearest the eye comes to its pivot; the farthest is the map's half-size × FAR_PER_RADIUS (320 m at least, MANUAL_FAR_LIMIT at most). */
export const NEAR_LIMIT = 2, FAR_PER_RADIUS = 2.5;
/** #10949: over the sky the wheel goes on at the pace of a point as far out as the pivot, and at least this far (where a flight ends). */
const SKY_PACE_DISTANCE = 16;
/** #10949: round a point farther off than this (metres) a drag turns slower, so the eye travels no farther than round one at this distance;
 * but never slower than SLOWEST_TURN (14 degrees for 100 px of 900), or a whole town seen from afar would hardly turn. */
export const FULL_TURN_DISTANCE = 60, SLOWEST_TURN = .35;
/** A thing's card waits out the double-click window before it opens (WorldHover.ts). The pivot doesn't wait. */
export const CLICK_PIVOT_DELAY_MS = 300;
/** B2 / Q1 (Gene, open): what arrows and right-drag do over the fixed pivot. 'head' (default): the head turns in place by a
 * {yaw, pitch} offset over the gaze at the pivot. 'orbit': the eye orbits the pivot (orbitEye). Both keep the pivot and the ring where they are; switching
 * is this constant (turnHead reads it). */
export type LookModel = 'head' | 'orbit';
export const LOOK_MODEL: LookModel = 'head';
/** Radians: + yaw turns right, + pitch tilts up, relative to the gaze from the eye at the pivot. */
export type HeadLook = { yaw: number; pitch: number };
/** The head turns up or down to PITCH_LIMIT (85°); an orbit may go on to straight above its pivot. */
const PITCH_LIMIT = Math.PI * .47, STRAIGHT = Math.PI * .4999;
const yawOf = (d: THREE.Vector3) => Math.atan2(d.x, -d.z), pitchOf = (d: THREE.Vector3) => Math.asin(Math.max(-1, Math.min(1, d.y)));
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const gazeFrom = (yaw: number, pitch: number) => new THREE.Vector3(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), -Math.cos(yaw) * Math.cos(pitch));
function toPivot(eye: THREE.Vector3, pivot: THREE.Vector3) { const d = pivot.clone().sub(eye); return d.lengthSq() < 1e-12 ? new THREE.Vector3(0, 0, -1) : d.normalize(); }
/** B2: the unit gaze of an eye at `eye` looking at `pivot` with head offset `look` (short of straight up or down). */
export function headGaze(eye: THREE.Vector3, pivot: THREE.Vector3, look: HeadLook): THREE.Vector3 {
  const d = toPivot(eye, pivot);
  return gazeFrom(yawOf(d) + look.yaw, Math.max(-STRAIGHT, Math.min(STRAIGHT, pitchOf(d) + look.pitch)));
}
/** B2: the head offset at which an eye looking at `pivot` sees along `gaze` (headGaze's inverse). */
export function lookFor(eye: THREE.Vector3, pivot: THREE.Vector3, gaze: THREE.Vector3): HeadLook {
  const d = toPivot(eye, pivot), g = gaze.clone().normalize();
  return { yaw: wrap(yawOf(g) - yawOf(d)), pitch: pitchOf(g) - pitchOf(d) };
}
/** #10949: a view held on a pivot: its heading and pitch, and the direction in which it sees the pivot, in its own frame (x right,
 * y up, -z ahead), so the pivot's place on the screen. */
export type HeldView = { yaw: number; pitch: number; place: THREE.Vector3 };
const rightOf = (yaw: number) => new THREE.Vector3(Math.cos(yaw), 0, Math.sin(yaw));
const upOf = (yaw: number, pitch: number) => new THREE.Vector3(-Math.sin(yaw) * Math.sin(pitch), Math.cos(pitch), Math.cos(yaw) * Math.sin(pitch));
/** #10949: where the eye of a level view stands, `distance` from the pivot, to see it at its place. The view's own heading and pitch
 * are given, never worked out from where the eye is: with the pivot's ray near straight down that has two answers. */
export function heldEye(pivot: THREE.Vector3, v: HeldView, distance: number): THREE.Vector3 {
  return pivot.clone().addScaledVector(rightOf(v.yaw), -v.place.x * distance).addScaledVector(upOf(v.yaw, v.pitch), -v.place.y * distance).addScaledVector(gazeFrom(v.yaw, v.pitch), v.place.z * distance);
}
/** Q1's alternative ('orbit'): the eye turned about the fixed pivot so the gaze turns by yaw/pitch, same distance; the gaze
 * stays between straight down (85°) and level. */
export function orbitEye(eye: THREE.Vector3, pivot: THREE.Vector3, yaw: number, pitch: number): THREE.Vector3 {
  const d = toPivot(eye, pivot), r = eye.distanceTo(pivot);
  return pivot.clone().addScaledVector(gazeFrom(yawOf(d) + yaw, Math.max(-PITCH_LIMIT, Math.min(0, pitchOf(d) + pitch))), -r);
}
/** #891 touch: a two-finger vertical drag rises this many metres per pixel near the ground, as many again for
 * every RISE_HEIGHT m higher (riseScale); a pinch's spread
 * ratio r zooms like a wheel by -ln(r) × PINCH_GAIN (spreading the fingers glides in toward the point between them). */
export const RISE_PER_PIXEL = .02, PINCH_GAIN = 1;
/** #891: a browser's own dblclick that follows a touch double-tap is the same gesture (it does not fly twice). */
const TOUCH_DBLCLICK_MS = 800;
const unit = (v: number) => Number.isFinite(v) ? Math.max(-1, Math.min(1, v)) : 0;
const RISE_HEIGHT = 8;
/** #10724: what counts as a floor or a ceiling: not a label, nor what the camera sees through. */
const stands = (o: THREE.Object3D) => o.visible && !(o as THREE.Sprite).isSprite && !o.userData.cameraTransparent;

/** Where the view ray from `camera` through the screen centre meets the drawn ground (or y = 0). */
export function centreGround(camera: THREE.Camera, scene: THREE.Object3D | null, maxDistance = 600): THREE.Vector3 | null {
  const origin = camera.getWorldPosition(new THREE.Vector3()), dir = camera.getWorldDirection(new THREE.Vector3());
  if (dir.y > -.02) return null; // looking at the horizon: no ground under the centre
  const height = (x: number, z: number) => (scene ? cameraGround.heightAt(scene, x, z) : null) ?? 0;
  let prev = 0, step = 1.5;
  for (let t = step; t <= maxDistance; t += step) {
    const p = origin.clone().addScaledVector(dir, t);
    if (p.y <= height(p.x, p.z)) {
      let lo = prev, hi = t; // refine
      for (let i = 0; i < 8; i++) { const m = (lo + hi) / 2, q = origin.clone().addScaledVector(dir, m); if (q.y <= height(q.x, q.z)) hi = m; else lo = m; }
      const hit = origin.clone().addScaledVector(dir, hi); hit.y = height(hit.x, hit.z); return hit;
    }
    prev = t; step = Math.min(12, step * 1.15);
  }
  return null;
}

/** Old Eden's terrain (±900 m; the far plane is set for it in LiveWorld). */
export const EDEN_TERRAIN_EXTENT = [-900, -900, 900, 900] as const;
/** C1: a wheel over HTML laid on the world (name tags, speech) zooms as it would over the canvas: re-dispatched there,
 * where your camera (or Follow's OrbitControls) reads it. Before, a Soul's tag drifting under the cursor ate every notch. */
export function forwardWheel(from: HTMLElement, canvas: HTMLElement): void {
  from.addEventListener('wheel', (e: WheelEvent) => {
    if (e.target === canvas) return;
    e.preventDefault(); e.stopPropagation();
    canvas.dispatchEvent(new WheelEvent('wheel', { deltaX: e.deltaX, deltaY: e.deltaY, deltaZ: e.deltaZ, deltaMode: e.deltaMode,
      clientX: e.clientX, clientY: e.clientY, screenX: e.screenX, screenY: e.screenY,
      ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey, metaKey: e.metaKey, bubbles: true, cancelable: true }));
  }, { passive: false });
}

/** C1: how far the eye may zoom out from its pivot for a world whose ground spans `extent`. */
export function farLimit(extent: readonly [number, number, number, number] | null | undefined): number {
  const r = extent ? Math.max(extent[2] - extent[0], extent[3] - extent[1]) / 2 : 0;
  return Math.min(MANUAL_FAR_LIMIT, Math.max(320, Number.isFinite(r) ? r * FAR_PER_RADIUS : 0));
}

/** #10950: a flight that sets the visitor down: its view goes from `from` to `to`; `lead`: how the height goes ahead (null: a dip to dark). */
type Land = { from: { yaw: number; pitch: number }; to: Landing; lead: number | null; /** #10951: with a dip, where the eye is when the picture is dark, and when that is. */ via?: V3; dark?: number; /** #10951: through an open door; `look`: when to look once more whether it is (0 to 1). */ way?: Way; look?: number;
  /** Still choosing where: the eye waits, a slice a frame. */ seek?: () => (() => void) | null };
/** Drawn, and nothing that the camera sees through (glass, mist). */
const shown = (o: THREE.Object3D) => { for (let p: THREE.Object3D | null = o; p; p = p.parent) if (!p.visible || p.userData.cameraTransparent) return false; return true; };
/** What hides the view: no body, no label. */
const hides = (o: THREE.Object3D) => (o as THREE.Mesh).isMesh && !o.userData.soulId && !o.userData.body && [(o as THREE.Mesh).material].flat().some((m) => !!m && m.visible && (!m.transparent || m.opacity >= .5));

/** #10950: whether the large meshes of `root` have their triangle cells; else they are gone on with for `ms`. */
function cellsReady(root: THREE.Object3D, ms: number): boolean {
  const until = performance.now() + ms, ray = new THREE.Raycaster(), at = new THREE.Vector3(), m = new THREE.Matrix4(); let all = true;
  root.traverse((o) => { if (all && large(o)) { const g = (o as THREE.Mesh).geometry; if (!g.boundingBox) g.computeBoundingBox(); m.copy(o.matrixWorld); const many = o as THREE.InstancedMesh; if (many.isInstancedMesh) { if (!many.count) return; many.getMatrixAt(0, m); m.premultiply(o.matrixWorld); }
    ray.ray.origin.copy(g.boundingBox!.getCenter(at).applyMatrix4(m)); ray.ray.direction.set(0, -1, 0); all = RAYS.ready([o], ray, Math.max(0, until - performance.now())); } });
  return all;
}
/** From this many triangles on, a mesh's cells are made in slices (WorldVisibilityInstances, SLICE). */
const large = (o: THREE.Object3D) => { const g = (o as THREE.Mesh).isMesh ? (o as THREE.Mesh).geometry : null; return !!g && ((g.index ?? g.attributes.position)?.count ?? 0) / 3 >= 16384; };

type Near = { o: THREE.Object3D; /** Balls round it, its children and each copy of it, in the world (x, y, z, radius); null: every ray asks it. */ balls: number[] | null };
/** #10950: the balls round an object, its children and its copies; false: something in it answers rays in its own way. */
function ballsOf(o: THREE.Object3D, add: (b: THREE.Sphere) => void): boolean {
  if (o.raycast === THREE.Mesh.prototype.raycast || o.raycast === THREE.InstancedMesh.prototype.raycast) {
    const g = (o as THREE.Mesh).geometry, many = o as THREE.InstancedMesh, one = new THREE.Sphere(), at = new THREE.Matrix4(); if (!g.boundingSphere) g.computeBoundingSphere();
    if (!many.isInstancedMesh) add(one.copy(g.boundingSphere!).applyMatrix4(o.matrixWorld)); else for (let i = 0; i < many.count; i++) { many.getMatrixAt(i, at); add(one.copy(g.boundingSphere!).applyMatrix4(at.premultiply(o.matrixWorld))); }
  } else if (o.raycast !== THREE.Object3D.prototype.raycast) return false;
  return o.children.every((child) => ballsOf(child, add));
}
/** #10950: of `roots`, the drawn objects within `reach` of the line from `a` to `b`. A landing asks some hundred rays, and each would walk them all. */
function drawnNear(roots: readonly THREE.Object3D[], a: THREE.Vector3, b: THREE.Vector3, reach: number): Near[] {
  const out: Near[] = [], line = new THREE.Line3(a, b), on = new THREE.Vector3();
  const walk = (o: THREE.Object3D) => {
    if (!o.visible || o.userData.cameraTransparent) return;
    if (o.raycast === THREE.Object3D.prototype.raycast) { for (const child of o.children) walk(child); return; }
    const balls: number[] = [], all = ballsOf(o, ({ center, radius }) => { if (!(line.closestPointToPoint(center, true, on).distanceTo(center) > radius + reach)) balls.push(center.x, center.y, center.z, radius); });
    if (!all || balls.length) out.push({ o, balls: all && !balls.some(Number.isNaN) ? balls : null });
  };
  for (const root of roots) if (shown(root)) walk(root);
  return out;
}
/** Whether the ray's piece of length `far` comes to one of the balls. */
function comesTo(balls: readonly number[], from: V3, dir: V3, far: number): boolean {
  for (let i = 0; i < balls.length; i += 4) {
    const x = balls[i] - from[0], y = balls[i + 1] - from[1], z = balls[i + 2] - from[2], r = balls[i + 3] + .01, s = Math.max(0, Math.min(far, x * dir[0] + y * dir[1] + z * dir[2]));
    if ((x - dir[0] * s) ** 2 + (y - dir[1] * s) ** 2 + (z - dir[2] * s) ** 2 <= r * r) return true;
  }
  return false;
}

/** #10189: clicks, double clicks and the wheel find what is under them by the page's triangle cells. */
const RAYS = new WorldVisibilityInstances(), CELLS_MS = 8, CELLS_FRAMES = 6;
export class WorldRtsCamera {
  readonly marker = new THREE.Group();
  private keys = new Set<string>();
  private rightHeld = false;
  private rightPointer:number|null=null;
  private lookPoint:{x:number;y:number}|null=null;
  private manualInput=false;
  private dragging = false;
  private markerAge = Infinity;
  private flight: { fromT: THREE.Vector3; toT: THREE.Vector3; fromP: THREE.Vector3; toP: THREE.Vector3; t: number; seconds?: number; land?: Land } | null = null;
  private dimmed = false;
  /** C1 zoom still to apply (natural log of the eye-pivot distance factor; + is out) and the point it scales about. */
  private zoomLog = 0;
  private zoomAt: { x: number; y: number } | null = null;
  private zoomAnchor: THREE.Vector3 | null = null;
  /** Frames the wheel's steps have waited for triangle cells. */
  private zoomWaited = 0;
  /** #10949: metres the wheel may go on toward a pivot that is only a stand-in (sky, or land past the far limit) before it looks again
   * for something under the cursor; 0: the pivot is a real point. */
  private standIn = 0;
  /** The zoom under way is the wheel's; a pinch keeps halving the distance to its point, a stand-in too. */
  private wheeled = false;
  /** #10949: a press on Broadcast's picture (the drag that takes it over turns round that point), and whether the last press set the pivot. */
  private pressed: { x: number; y: number } | null = null;
  private pressSet = false;
  private pressedAt = { x: 0, y: 0 };
  private listeners: [EventTarget, string, EventListener, AddEventListenerOptions?][] = [];
  private ring: THREE.Mesh;
  private dot: THREE.Mesh;
  private material = new THREE.MeshBasicMaterial({ color: '#fff3c4', transparent: true, opacity: 0, depthTest: false, side: THREE.DoubleSide });
  private boundControls: OrbitControls | null = null;
  /** B2a: the pivot; `written` is the eye and controls.target as this module last left them (to tell an outside re-frame). */
  readonly pivot = new THREE.Vector3();
  private written: { eye: THREE.Vector3; target: THREE.Vector3 } | null = null;
  /** B2: the head offset over the gaze at the pivot. */
  private look: HeadLook = { yaw: 0, pitch: 0 };
  /** #10949: the view a chosen pivot is held in; null: none was chosen, or the view is on its pivot. While there is one, OrbitControls
   * turns `orbiter`, which looks straight at the pivot, in place of the camera: its turn is the view's (take), it can't pass
   * straight down, and between two frames the camera stays as it was drawn, so a click finds what is seen. */
  private held: HeldView | null = null;
  private orbiter = new THREE.PerspectiveCamera();
  /** Where `orbiter` was put, how far from the pivot, and where the camera stood then. */
  private lent = { at: new THREE.Vector3(), distance: 0, eye: new THREE.Vector3() };
  /** #891 touch Free camera (touch/WorldTouchFree.ts): the stick's deflection, metres still to rise, whether a finger is
   * down (one take-over per gesture, as the right button keeps), and when a double-tap last flew. */
  private stick = { forward: 0, right: 0 };
  private riseBy = 0;
  /** #10724: the eased movement, the speed at the eye's height and the floor of an upstairs room. */
  private glide = new CameraGlide();
  private heightSpeed = new HeightSpeed();
  private indoorFloor = new IndoorFloor();
  /** The eye's height as update() last left it, and the metres it was moved up or down from outside since the last movement frame. */
  private leftAt: number | null = null;
  private lifted = 0;
  private columnCaster = new THREE.Raycaster();
  /** This frame: the eye is being moved by the keys, the stick or a rise; the view was aimed at a point by a flight or from outside. */
  private moving = false;
  private aimed = false;
  private touchHeld = false;
  /** #11104: the buttons and fingers down on the picture. Kept here: `dragging` ends in the middle of the drag that takes Broadcast over. */
  private down = new Set<number>();
  private touchFlewAt = -Infinity;
  private onStart = () => { this.dragging = true; this.markerAge = 0; };
  private onEnd = () => { this.dragging = false; };
  private onChange = () => { if (this.dragging) this.markerAge = 0; };

  private canvas: HTMLCanvasElement;
  private camera: THREE.PerspectiveCamera;
  private o: RtsOptions;
  constructor(canvas: HTMLCanvasElement, camera: THREE.PerspectiveCamera, o: RtsOptions) {
    this.canvas = canvas; this.camera = camera; this.o = o;
    this.marker.name = 'rts-pivot-marker'; this.marker.renderOrder = 999; this.marker.visible = false;
    this.ring = new THREE.Mesh(new THREE.RingGeometry(.42, .5, 40).rotateX(-Math.PI / 2), this.material);
    this.dot = new THREE.Mesh(new THREE.CircleGeometry(.07, 16).rotateX(-Math.PI / 2), this.material);
    this.marker.add(this.ring, this.dot);
    const doc = canvas.ownerDocument, win = doc.defaultView;
    const listen = (t: EventTarget, name: string, cb: (e: any) => void, opt?: AddEventListenerOptions) => { t.addEventListener(name, cb, opt); this.listeners.push([t, name, cb, opt]); };
    // Keys work when the scene has focus, or when nothing else does (a fresh page: just press W).
    // VF6: also when a panel has focus (the Soul card focuses its name; Follow is a button on it), so pressing W
    // while following breaks out. Ordinary buttons also allow head controls immediately after Follow.
    // Arrows/PageUp/PageDown keep scrolling a focused panel; interactive widgets retain their keys below.
    const panelFocus = () => { const a = doc.activeElement; return !!a && a !== canvas && a !== doc.body && a.tagName !== 'BUTTON'; };
    const ours = (e: KeyboardEvent) => !editableEvent(e) && !e.ctrlKey && !e.metaKey && !doc.querySelector('[aria-modal="true"]')
      && (doc.activeElement === canvas || doc.activeElement === doc.body || doc.activeElement === null
        || (!doc.activeElement.closest('[role=dialog],[role=radiogroup],[role=listbox],[role=menu],[role=slider]') && (!panelFocus() || /^Key[WASDQERF]$|^(Shift|Alt)/.test(e.code))));
    if (win) {
      listen(win, 'keydown', (e: KeyboardEvent) => {
        if(e.key==='Escape'&&!editableEvent(e)){this.clearInput();return;}
        if((e.code==='Home'||e.code==='KeyH')&&!e.altKey&&!e.shiftKey&&this.o.home&&ours(e)&&this.enabledNow()!==false&&this.o.mode()!=='follow'){
          e.preventDefault();this.clearInput();this.o.home();return;}
        if (!ours(e) || !manualCameraKeys.has(e.code) || this.enabledNow() === false) return;
        e.preventDefault(); this.keys.add(e.code);this.flight=null;this.stopZoom();
      });
      listen(win, 'keyup', (e: KeyboardEvent) => { this.keys.delete(e.code); });
      listen(win, 'blur', () => this.clearInput());
    }
    listen(canvas,'blur',()=>this.clearInput(true));  // choosing a Soul or a thing blurs the canvas: the landing goes on
    listen(doc,'visibilitychange',()=>{if(doc.hidden)this.clearInput();});
    const lift=(e:PointerEvent)=>{this.down.delete(e.pointerId);};
    if(win){for(const name of ['pointerup','pointercancel'])listen(win,name,lift,{capture:true});listen(win,'blur',()=>this.down.clear());}
    listen(canvas,'pointermove',(e:PointerEvent)=>{if(e.buttons===0)lift(e);},{capture:true});  // let go outside the window
    listen(canvas,'pointerdown',(e:PointerEvent)=>{
      this.down.add(e.pointerId);this.pressedAt={x:e.clientX,y:e.clientY};if(e.button===2||!this.flight?.land)this.flight=null;  // #10950: a click in the air lets the landing go on, a drag ends it
      this.stopZoom();this.pressed=null;this.pressSet=false;if(this.enabledNow()===false)return;
      if(e.button!==2){if(e.pointerType!=='touch'&&!this.flight)this.press(e.clientX,e.clientY);return;}
      this.rightHeld=true;this.rightPointer=e.pointerId;this.lookPoint={x:e.clientX,y:e.clientY};
      canvas.focus({preventScroll:true});canvas.setPointerCapture?.(e.pointerId);
      e.preventDefault();e.stopImmediatePropagation();
    },{capture:true});
    listen(canvas,'pointermove',(e:PointerEvent)=>{
      if(this.flight?.land&&e.buttons&&e.pointerType!=='touch'&&Math.hypot(e.clientX-this.pressedAt.x,e.clientY-this.pressedAt.y)>6){this.flight=null;this.pressed={x:e.clientX,y:e.clientY};}
      if(!this.rightHeld||!this.lookPoint||this.enabledNow()===false)return;
      const dx=e.clientX-this.lookPoint.x,dy=e.clientY-this.lookPoint.y;this.lookPoint={x:e.clientX,y:e.clientY};
      if(dx||dy){this.startManualInput();this.turnHead(dx*.004,-dy*.004);this.markerAge=0;}
      e.preventDefault();e.stopImmediatePropagation();
    },{capture:true});
    const endLook=(e:PointerEvent)=>{this.pressed=null;if(e.pointerId===this.rightPointer){this.releaseLook();this.manualInput=false;}};
    listen(doc,'pointerup',endLook);listen(canvas,'pointercancel',endLook);
    listen(canvas,'lostpointercapture',endLook);
    listen(canvas, 'contextmenu', (e: Event) => e.preventDefault());
    // C1: your camera's wheel (and Broadcast's, which it takes over). Capture: runs before OrbitControls' own dolly, which
    // turned the view at shallow angles (zoomToCursor re-aims below 20°) and stopped at 320 m. Follow keeps OrbitControls'
    // 2.4–40 m zoom; Free camera keeps WorldNavigation's; touch pinch stays OrbitControls'.
    listen(canvas, 'wheel', (e: WheelEvent) => {
      const mode = this.o.mode();
      if (this.enabledNow() === false || mode === 'follow') return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (mode !== 'manual') this.o.takeOver();
      this.flight = null;
      const px = e.deltaY * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1) * (e.ctrlKey ? 10 : 1);
      if (!Number.isFinite(px) || !px) return;
      if (!this.zoomAt || Math.hypot(e.clientX - this.zoomAt.x, e.clientY - this.zoomAt.y) > 3) { this.zoomAt = { x: e.clientX, y: e.clientY }; this.zoomAnchor = null; }
      this.wheeled = true; this.zoomLog = Math.max(-3, Math.min(3, this.zoomLog + Math.max(-.35, Math.min(.35, px * ZOOM_PER_PIXEL))));
      this.markerAge = 0;
    }, { capture: true, passive: false });
    listen(canvas, 'dblclick', (e: MouseEvent) => { if (performance.now() - this.touchFlewAt < TOUCH_DBLCLICK_MS) return; this.flyToPointer(e); });
  }
  private releaseLook(){
    const id=this.rightPointer;this.rightHeld=false;this.rightPointer=null;this.lookPoint=null;
    if(id!==null&&this.canvas.hasPointerCapture?.(id))this.canvas.releasePointerCapture(id);
  }
  private clearInput(land=false){this.keys.clear();this.releaseLook();this.manualInput=false;if(!land||!this.flight?.land)this.flight=null;this.stopZoom();this.pressed=null;this.stick={forward:0,right:0};this.riseBy=0;this.glide.stop();}
  /** #891: touch drives your camera only (Follow and Broadcast keep OrbitControls' touch mapping). */
  private touchable(){return this.enabledNow()!==false&&this.o.mode()==='manual';}
  /** #891: the floating stick's deflection, forward/right in -1..1; WASD's path moves the eye (and pivot) each frame. */
  setStick(forward:number,right:number){
    this.stick={forward:unit(forward),right:unit(right)};
    if(this.walking){this.flight=null;this.stopZoom();}
  }
  /** #891: the stick is deflected (walking, or the long-press auto-walk). */
  get walking(){return !!(this.stick.forward||this.stick.right);}
  /** #11104: the hand turns, drags or zooms the view now (the stick only walks): nothing else may change the picture under it. */
  get inHand(){return this.down.size>0&&!this.walking||this.zoomLog!==0;}
  /** #891: a finger is down in your camera: like the held right button, one take-over for the whole gesture. */
  setTouchHeld(held:boolean){this.touchHeld=held;}
  /** #891: one-finger look, as right-drag: the head turns over the fixed pivot. */
  touchLook(dx:number,dy:number){
    if(!this.touchable()||(!dx&&!dy))return;
    this.flight=null;this.startManualInput();this.turnHead(dx*.004,-dy*.004);this.markerAge=0;
  }
  /** #891: a finished touch look keeps where you look: the pivot moves onto the gaze (the ground under the screen centre,
   * else the point along the gaze at the old distance) and the head offset becomes zero, so the next pinch or orbit does not
   * swing the view back. The eye and the view do not move. */
  touchLookEnd(){
    if(!this.touchable()||!this.lookActive())return;
    const c=this.adopt();this.camera.updateMatrixWorld();
    const eye=this.camera.position,gaze=this.camera.getWorldDirection(new THREE.Vector3()),d=Math.max(NEAR_LIMIT,eye.distanceTo(this.pivot));
    const ground=centreGround(this.camera,this.o.scene(),Math.max(600,d*1.5));
    let t=ground&&ground.distanceTo(eye)>=1?ground.distanceTo(eye):d;
    // The new pivot stays inside the eye guard's rectangle (pivotRect), so a nearly level look never leaves it beyond reach.
    const ok=(k:number)=>this.pivotInBounds(eye.clone().addScaledVector(gaze,k));
    if(!ok(t)){
      if(!ok(NEAR_LIMIT))return;  // the eye is outside the map: keep the head offset
      let lo=NEAR_LIMIT,hi=t;for(let i=0;i<20;i++){const m=(lo+hi)/2;if(ok(m))lo=m;else hi=m;}t=lo;
    }
    this.pivot.copy(eye).addScaledVector(gaze,t);
    this.look={yaw:0,pitch:0};this.held=null;this.write(c);this.lend(c);this.camera.up.set(0,1,0);this.camera.lookAt(this.pivot);
  }
  /** #891: two-finger vertical drag (pixels, + down) rises or lowers the eye on the next frame, as Q/E. */
  touchRise(dy:number){
    if(!this.touchable()||!Number.isFinite(dy)||!dy)return;
    this.flight=null;
    const scale=this.riseScale();this.riseBy=Math.max(-4*scale,Math.min(4*scale,this.riseBy-dy*RISE_PER_PIXEL*scale));
  }
  /** #891: pinch, as the wheel: zoom toward the point between the fingers (fixed from the gesture's start). */
  touchPinch(x:number,y:number,ratio:number,start:boolean){
    if(!this.touchable()||!Number.isFinite(ratio)||ratio<=0||ratio===1)return;
    this.flight=null;
    if(start||!this.zoomAt){this.zoomAt={x,y};this.zoomAnchor=null;}
    this.wheeled=false;this.zoomLog=Math.max(-3,Math.min(3,this.zoomLog-Math.log(ratio)*PINCH_GAIN));
    this.markerAge=0;
  }
  /** #891: our own double-tap (iOS Safari does not fire dblclick reliably): fly there, as a double-click. */
  touchFly(x:number,y:number){
    if(!this.touchable())return;
    this.touchFlewAt=performance.now();this.flyToPointer({clientX:x,clientY:y});
  }
  private stopZoom(){this.zoomLog=0;this.zoomWaited=0;this.zoomAnchor=null;this.zoomAt=null;}
  /** C1: the far zoom limit for this world. */
  farLimit(){return farLimit(this.o.extent?.());}
  private pointerRay(x:number,y:number){
    const rect=this.canvas.getBoundingClientRect(),ray=new THREE.Raycaster();
    ray.setFromCamera(new THREE.Vector2(((x-rect.left)/rect.width)*2-1,-((y-rect.top)/rect.height)*2+1),this.camera);return ray;
  }
  /** The first visible pickable surface under the pointer that the camera does not see through (glass, mist) and the way it faces, else the drawn ground, else y = 0 (within the far limit). */
  private pick(x:number,y:number):{point:THREE.Vector3;normal:THREE.Vector3|null;wild?:boolean}|null{
    this.camera.updateMatrixWorld();const ray=this.pointerRay(x,y),far=Math.max(600,this.farLimit()*1.5);
    for (const hit of RAYS.nearest(this.o.pickRoots(), ray)) if ((hit.object as THREE.Mesh).isMesh && shown(hit.object) && hit.distance > .5) {
      const m=hit.object.matrixWorld.clone(),copy=hit.object as THREE.InstancedMesh;if(copy.isInstancedMesh&&hit.instanceId!==undefined){const at=new THREE.Matrix4();copy.getMatrixAt(hit.instanceId,at);m.multiply(at);}
      const n=hit.face?hit.face.normal.clone().applyNormalMatrix(new THREE.Matrix3().getNormalMatrix(m)):null;if(n&&n.dot(ray.ray.direction)>0)n.negate();
      return {point:hit.point.clone(),normal:n&&Number.isFinite(n.x)?n:null,wild:!!hit.object.userData.scatter};
    }
    const land=this.pickLand(x,y);return land&&{point:land,normal:null};
  }
  /** The first thing under the pointer that needs no waiting: a large mesh without its triangle cells is its box. The land counts too, and
   *  a box the eye is in, or the land's own, does not. */
  private pickLate(x:number,y:number):THREE.Vector3|null{
    const land=this.pickLand(x,y),ray=this.pointerRay(x,y),eye=ray.ray.origin.clone(),box=new THREE.Box3(),at=new THREE.Vector3();let first=land;
    const take=(p:THREE.Vector3)=>{const d=p.distanceTo(eye);if(d>.5&&(!first||d<first.distanceTo(eye)))first=p.clone();};
    RAYS.under(this.o.pickRoots(),ray,o=>{
      if(!shown(o))return false;if(!large(o)||cellsReady(o,0))return true;
      if(!(o as THREE.InstancedMesh).isInstancedMesh){box.setFromObject(o);if(!box.containsPoint(eye)&&ray.ray.intersectBox(box,at)&&!(land&&box.distanceToPoint(land)<.1&&this.isLand(box)))take(at);}return false;
    },h=>{if((h.object as THREE.Mesh).isMesh)take(h.point);});
    return first;
  }
  /** Whether a box is the land's own: somewhere in it the land reaches the upper half. (A house has the land at its foot.) */
  private isLand(box:THREE.Box3):boolean{
    const scene=this.o.scene(),{min,max}=box,N=8;if(!scene)return false;if(max.y-min.y<.5)return true;
    for(let i=0;i<=N;i++)for(let k=0;k<=N;k++){const h=cameraGround.heightAt(scene,min.x+(max.x-min.x)*i/N,min.z+(max.z-min.z)*k/N);if(h!==null&&h>(min.y+max.y)/2)return true;}
    return false;
  }
  private pickLand(x:number,y:number):THREE.Vector3|null{
    this.camera.updateMatrixWorld();const {ray}=this.pointerRay(x,y),far=Math.max(600,this.farLimit()*1.5),scene=this.o.scene(),ground=scene?cameraGround.along(scene,ray.origin,ray.direction,far):null;if(ground)return ground;
    const g=ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0,1,0),0),new THREE.Vector3());return g&&ray.origin.distanceTo(g)<far?g:null;
  }
  private pickPoint(x:number,y:number){return this.pick(x,y)?.point??null;}
  /** A plain click or tap (LiveWorld calls this after its own selection). A press has set its pivot already; a tap sets it here.
   * Manual camera only: Follow and Broadcast ignore it. */
  clickPivot(e:{clientX:number;clientY:number;pointerType?:string}){
    const set=this.pressSet;this.pressSet=false;
    if(!set&&!this.flight?.land&&this.enabledNow()!==false&&this.o.mode()==='manual')this.pivotAt(e.clientX,e.clientY);
  }
  /** #10949: a mouse press. On Broadcast's picture it waits for the drag that takes the camera (update). */
  private press(x:number,y:number){
    const mode=this.o.mode();if(mode==='broadcast')this.pressed={x,y};
    if(mode==='manual'){this.pivotAt(x,y);this.pressSet=true;}
  }
  /** #10949: the first thing under the pointer becomes the pivot; the eye and the view stay. A press ends what is left of an earlier
   * drag's glide. The wheel lets it run out, unless its point is farther off than the last: the same turn would be a leap there. */
  private pivotAt(x:number,y:number,wheel=false,late=false){
    this.adopt();const eye=this.camera.position,was=eye.distanceTo(this.pivot),point=this.withinReach(late?this.pickLate(x,y):this.pickPoint(x,y),x,y);
    this.choosePivot(point,wheel&&eye.distanceTo(point)<=was*1.25);this.markerAge=0;
  }
  private choosePivot(point:THREE.Vector3,glide=false){
    const c=this.adopt();if(!glide)this.stopGlide(c);c.zoomToCursor=false;  // a middle-drag dollies along the line to the pivot, which stays at its place
    this.pivot.copy(point);this.write(c);this.keepView();this.lend(c);
  }
  /** What is left of an earlier drag's damping does not turn the view round a new pivot. */
  private stopGlide(c:OrbitControls){
    if(!c.enableDamping)return;const {position,quaternion}=this.camera,p=position.clone(),q=quaternion.clone();
    c.enableDamping=false;c.update();c.enableDamping=true;position.copy(p);quaternion.copy(q);
  }
  /** Hold the view as it is now, the pivot at its place in it. */
  private keepView(){
    this.camera.updateMatrixWorld();const eye=this.camera.position,gaze=this.camera.getWorldDirection(new THREE.Vector3()),right=new THREE.Vector3().setFromMatrixColumn(this.camera.matrixWorld,0);
    const yaw=Math.atan2(right.z,right.x),pitch=Math.atan2(gaze.y,Math.hypot(gaze.x,gaze.z)),d=toPivot(eye,this.pivot);  // the heading by the right hand: looking down, the gaze has none
    this.held={yaw,pitch,place:new THREE.Vector3(d.dot(rightOf(yaw)),d.dot(upOf(yaw,pitch)),-d.dot(gazeFrom(yaw,pitch))).normalize()};
    this.look=lookFor(eye,this.pivot,gaze);
  }
  private aim(v:HeldView){const eye=this.camera.position;this.camera.up.set(0,1,0);this.camera.lookAt(eye.clone().add(gazeFrom(v.yaw,v.pitch)));this.camera.updateMatrixWorld();}
  /** Give OrbitControls what it turns: `orbiter` as the view is held now, else the camera itself. */
  private lend(c:OrbitControls){
    const v=this.held,o=this.orbiter,eye=this.camera.position;if(!v){if(c.object===o){c.object=this.camera;c.rotateSpeed=1;}return;}
    const distance=eye.distanceTo(this.pivot);c.rotateSpeed=Math.max(SLOWEST_TURN,Math.min(1,FULL_TURN_DISTANCE/distance));o.fov=this.camera.fov;o.aspect=this.camera.aspect;o.zoom=this.camera.zoom;
    o.position.copy(this.pivot).addScaledVector(gazeFrom(v.yaw,v.pitch),-distance);o.lookAt(this.pivot);o.updateMatrix();
    this.lent.at.copy(o.position);this.lent.distance=distance;this.lent.eye.copy(eye);c.object=o;
  }
  /** What OrbitControls did with `orbiter` (a turn, a dolly, a pan), done with the held view: the pivot stays at its place on the screen,
   * horizon level. The view stops at PITCH_LIMIT, and where the eye would come to the ground. */
  private take(c:OrbitControls){
    const o=this.orbiter,v=this.held!,panned=c.target.distanceTo(this.written!.target)>1e-6;
    if(!panned&&o.position.distanceTo(this.lent.at)<=1e-9*Math.max(1,this.lent.distance))return;
    const d=c.target.clone().sub(o.position);let distance=d.length();if(Math.abs(distance-this.lent.distance)<1e-9*distance)distance=this.lent.distance;
    const limit=Math.max(PITCH_LIMIT,Math.abs(v.pitch)),to={yaw:yawOf(d),pitch:Math.max(-limit,Math.min(limit,Math.atan2(d.y,Math.hypot(d.x,d.z)))),place:v.place};
    const turned=Math.abs(wrap(to.yaw-v.yaw))+Math.abs(to.pitch-v.pitch)>1e-9;if(!turned){to.yaw=v.yaw;to.pitch=v.pitch;}
    if(panned)this.pivot.copy(c.target);
    if(turned)to.pitch=this.pitchAboveGround(to,distance,limit);
    else if(!panned&&distance<this.lent.distance&&!this.clearOfGround(heldEye(this.pivot,to,distance),gazeFrom(to.yaw,0)))distance=this.lent.distance;
    this.held=to;this.camera.position.copy(heldEye(this.pivot,to,distance));if(turned)this.aim(to);
    this.look=lookFor(this.camera.position,this.pivot,gazeFrom(to.yaw,to.pitch));this.write(c);this.lend(c);
  }
  /** The pitch nearest to the one asked for, on its way down, at which the eye stands clear of the ground. */
  private pitchAboveGround(v:HeldView,distance:number,limit:number){
    const ahead=gazeFrom(v.yaw,0),ok=(pitch:number)=>this.clearOfGround(heldEye(this.pivot,{...v,pitch},distance),ahead);if(ok(v.pitch))return v.pitch;
    for(let low=v.pitch;low>-limit;){let high=low;low=Math.max(-limit,low-Math.PI/180);if(!ok(low))continue;for(let i=0;i<16;i++){const m=(low+high)/2;if(ok(m))low=m;else high=m;}return low;}
    return v.pitch;  // nowhere: the page lifts the eye
  }
  /** The ground margin the page keeps (CameraGroundClamp.apply), under `q` and 1.5 m ahead of it. */
  private clearOfGround(q:THREE.Vector3,ahead:THREE.Vector3,more=-1e-6){
    const scene=this.o.scene();if(!scene)return true;const g0=cameraGround.heightAt(scene,q.x,q.z),g1=cameraGround.heightAt(scene,q.x+ahead.x*1.5,q.z+ahead.z*1.5);
    const g=g0===null?g1:g1===null?g0:Math.max(g0,g1);return g===null||q.y>=g+CAMERA_GROUND_MARGIN+more;
  }
  /** `p` when it is within the zoom's limits, else a point on the pointer's ray: over the sky or past the far limit as far out as
   * the pivot was, and never nearer than NEAR_LIMIT (OrbitControls would push the eye back from it). */
  private withinReach(p:THREE.Vector3|null,x:number,y:number){
    const eye=this.camera.position,far=this.farLimit(),d=p?p.distanceTo(eye):Infinity;this.standIn=0;if(p&&d>=NEAR_LIMIT&&d<=far)return p;
    const ray=this.pointerRay(x,y).ray,out=d<NEAR_LIMIT?NEAR_LIMIT:Math.max(NEAR_LIMIT,Math.min(far,eye.distanceTo(this.pivot)));
    if(d>far)this.standIn=Math.min(d-far,Math.max(SKY_PACE_DISTANCE,out));
    return ray.origin.clone().addScaledVector(ray.direction,out);
  }
  /** Discard an old orbit gesture/damping once, before direct eye-relative controls. */
  private startManualInput(){
    if(!this.manualInput){this.o.takeOver();this.manualInput=true;this.dragging=false;this.flight=null;}
    return this.bind();
  }
  private enabledNow() { return this.o.enabled ? this.o.enabled() : true; }
  /** B2a: bind the controls and take over an outside change of controls.target as the pivot. An outside re-aim (the eye-to-
   * target direction changed: a framing, Follow, Broadcast) also drops the head offset; eye and target moved together (a
   * pan, a boundary push) keep it. */
  private adopt() {
    const c = this.bind(), w = this.written, eye = this.camera.position, moved = !w || c.target.distanceTo(w.target) > 1e-6;  // OrbitControls rounds its target anew
    if (this.held && this.o.mode() !== 'manual') { this.held = null; this.look = { yaw: 0, pitch: 0 }; this.lend(c); }
    if (this.held && !(eye.distanceTo(this.lent.eye) > 1e-9)) {
      const o = this.orbiter;
      // A pan moves `orbiter` along with the target; whoever else sets the target does not.
      if (c.object === o && (!moved || o.position.distanceTo(this.lent.at) > 1e-9 && Math.abs(o.position.distanceTo(c.target) - this.lent.distance) < 1e-3 * this.lent.distance)) { this.take(c); return c; }
      if (!moved) { this.aim(this.held); this.lend(c); return c; }  // new controls
    } else if (this.held && !moved) { this.keepView(); this.write(c); this.lend(c); return c; }  // the eye was set from outside
    if (moved) {
      if (!w || toPivot(w.eye, w.target).angleTo(toPivot(eye, c.target)) > 1e-4) { this.look = { yaw: 0, pitch: 0 }; this.held = null; this.aimed = true; }
      this.pivot.copy(c.target); this.write(c); this.lend(c);
    }
    return c;
  }
  /** B2a: controls.target := the pivot (OrbitControls orbits and dollies about it). */
  private write(c: OrbitControls) {
    c.target.copy(this.pivot);
    if (this.written) { this.written.eye.copy(this.camera.position); this.written.target.copy(this.pivot); }
    else this.written = { eye: this.camera.position.clone(), target: this.pivot.clone() };
  }
  private lookActive() { return !!(this.look.yaw || this.look.pitch); }
  /** B2: an arrow or right-drag turn. The pivot never moves. */
  private turnHead(yaw: number, pitch: number) {
    if (!yaw && !pitch) return;
    const c = this.adopt();
    if (this.held && LOOK_MODEL === 'head') {
      const v = this.held, most = Math.max(PITCH_LIMIT, Math.abs(v.pitch)); this.aim({ ...v, yaw: v.yaw + yaw, pitch: Math.max(-most, Math.min(most, v.pitch + pitch)) }); this.keepView(); this.lend(c); return;
    }
    this.held = null; this.lend(c);
    if (LOOK_MODEL === 'orbit') { this.camera.position.copy(orbitEye(this.camera.position, this.pivot, yaw, pitch)); this.write(c); if (!this.applyLook()) this.camera.lookAt(this.pivot); return; }
    const base = pitchOf(toPivot(this.camera.position, this.pivot)), limit = Math.max(PITCH_LIMIT, Math.abs(base + this.look.pitch));
    this.look = { yaw: wrap(this.look.yaw + yaw), pitch: Math.max(-limit, Math.min(limit, base + this.look.pitch + pitch)) - base };
    this.applyLook();
  }
  /** Orient the camera: the gaze at the pivot turned by the head offset, level horizon. False when there is no offset. */
  private applyLook() {
    if (this.held || !this.look.yaw && !this.look.pitch) return false;
    const eye = this.camera.position; this.camera.up.set(0, 1, 0); this.camera.lookAt(eye.clone().add(headGaze(eye, this.pivot, this.look)));
    this.camera.updateMatrixWorld(); return true;
  }
  /** B2: per frame after controls.update(): take its turn into the held view and hold that, or, where it aimed the camera itself,
   * re-apply the head offset. */
  afterControls() { if (this.o.mode() === 'manual' && this.enabledNow() !== false) { this.adopt(); if (this.held) this.aim(this.held); else this.applyLook(); } }
  /** After update(), the page raised the eye by `metres` to keep it off the ground. The pivot rises by the same, so the view
   * keeps its pitch and heading: only the viewer's own look turns it. A pivot the viewer chose stays where it is in the world (the view
   * keeps too). In a left-drag orbit, a flight or a framing from outside the view keeps to its pivot instead. False: not this camera's frame, or its target is somebody else's. */
  raised(metres: number): boolean {
    const w = this.written, eye = this.camera.position;
    if (this.o.mode() !== 'manual' || this.enabledNow() === false || !w || this.o.controls().target.distanceTo(w.target) > 1e-6) return false;  // OrbitControls rounds its target anew
    const orbited = Math.hypot(eye.x - w.eye.x, eye.y - metres - w.eye.y, eye.z - w.eye.z) > 1e-5;
    if (this.moving || !this.aimed && !orbited && !this.held) this.pivot.y += metres;
    else if (this.held) this.keepView();
    else { this.camera.up.set(0, 1, 0); this.camera.lookAt(this.pivot); this.applyLook(); }
    const c = this.bind(); this.write(c); this.lend(c); return true;
  }
  /** Diagnostics/tests: the current head offset. */
  get headLook(): Readonly<HeadLook> { return this.look; }
  /** Keep the controls' start/end hooks on the current controls object (it is recreated on input release). */
  private bind() {
    const c = this.o.controls();
    if (c === this.boundControls) return c;
    this.boundControls?.removeEventListener('start', this.onStart); this.boundControls?.removeEventListener('end', this.onEnd); this.boundControls?.removeEventListener('change', this.onChange);
    this.dragging = false;  // a drag on the old one never says its end
    c.addEventListener('start', this.onStart); c.addEventListener('end', this.onEnd); c.addEventListener('change', this.onChange);
    this.boundControls = c; return c;
  }
  get following() { return this.o.mode() === 'follow'; }

  /** #10950, double click or double tap: down to a person's height before what is under the pointer, looking ahead (camera/landing.ts). */
  flyToPointer(e: { clientX: number; clientY: number }) {
    if (this.enabledNow() === false) return;
    const inner=inside;if(!inner)void loadInside();  // one that comes while this click is being answered is for the next
    const focus=this.o.focusAt?.(e.clientX,e.clientY)??null,nodes=this.o.nodes?.()??null,found=this.pick(e.clientX,e.clientY);if(!found&&!(nodes&&inner?.roomIn(nodes,this.camera.position.toArray())))return;this.o.takeOver();
    const hit=found??{point:this.pointerRay(e.clientX,e.clientY).ray.at(60,new THREE.Vector3()),normal:null};  // the sky: a window leads out all the same (#10951)
    const eye=this.camera.position.toArray(),half=Math.tan(PAGE_LENS*Math.PI/360);  // #11104: the lens it lands with, not Broadcast's, which may still be on
    const click:Click={eye,yaw:this.heading(),point:hit.point.toArray(),normal:hit.normal?.toArray()??null,half,aspect:this.camera.aspect,...(focus?'soul' in focus?focus:{thing:focus}:{})};
    const {world,ready}=this.landingWorld(hit.point),memo=new Map<string,unknown>(),thing=focus&&'node' in focus?focus.node??null:null;
    const next=choosing(world,all=>{
      let mine=0;const w:LandingWorld={...all,solid:(a,u,far)=>{mine++;return all.solid(a,u,far);}};
      const entry=inner?.enterBuilding({click,world:w,nodes,thing,wild:found?.wild,memo})??null;  // #10951: does this click mean "go inside", or out again?
      if(entry==='stay'||!entry&&!found)return 'stay' as const;
      const to=entry&&!entry.met?null:landing(click,all.cut===undefined?all:{...all,cut:Math.max(0,all.cut-mine)}),there=!entry||!!to&&inner!.roomIn(nodes!,to.eye,memo)===entry.room;  // a thing or the floor in the room: the landing before it, when that is in the room
      const door=(at:V3)=>nodes&&inner?.throughDoor(w,nodes,eye,at,memo)||null;  // open: in, or out, through it; else the picture goes dark on the way
      if(entry&&!there){const lead=entry.how==='doorstep'?wayThere(w,eye,entry.to.eye):null;return {to:entry.to,place:new THREE.Vector3(...entry.pivot),lead,toward:entry.by?new THREE.Vector3(...entry.by):hit.point,way:lead===null?door(entry.to.eye):null};}
      const lead=to&&wayThere(w,eye,to.eye);return to&&{to,place:hit.point,lead,toward:null,way:lead===null?door(to.eye):null};
    },CHOOSE_MS,ready,CHOOSE_LIMIT);
    const seek=()=>{const at=next()?.chosen;return at===undefined?null:()=>{if(at&&at!=='stay')this.flyToShot(at.to,at.place,at.lead,at.toward,at.way);else{this.flight=null;if(!at)this.flyTo(hit.point);}};},now=seek();if(now){now();return;}
    const view=this.camera.getWorldDirection(new THREE.Vector3()),here={yaw:this.heading(),pitch:pitchOf(view)};
    this.flyToShot({eye,...here},hit.point);Object.assign(this.flight!,{seconds:Infinity,land:{from:here,to:{eye,...here},lead:1,seek}});
  }
  /** A landing is on its way, or being chosen. */
  get landing(){return !!this.flight?.land;}
  /** The way the picture is turned, by its right hand: looking down, the gaze has none. */
  private heading(){this.camera.updateMatrixWorld();const right=new THREE.Vector3().setFromMatrixColumn(this.camera.matrixWorld,0);return Math.atan2(right.z,right.x);}
  private landingWorld(place:THREE.Vector3):{world:LandingWorld;ready:(ms:number)=>boolean}{
    let roots=drawnNear(this.o.solids?.()??this.o.pickRoots(),this.camera.position,place,45),waited=0,prepared=false;const begun=performance.now();const scene=this.o.scene(),ray=this.columnCaster,met:THREE.Object3D[]=[];
    const ready=(ms:number)=>{
      if(prepared)return true;const until=performance.now()+ms;waited++;
      const late=roots.filter(({o})=>!cellsReady(o,Math.max(0,until-performance.now())));if(late.length&&waited<=CHOOSE_FRAMES&&performance.now()-begun<CHOOSE_LIMIT/2)return false;
      if(late.length)roots=roots.filter(x=>!late.includes(x));return prepared=true;  // one that changes every frame is never ready
    };
    const world:LandingWorld={bodies:this.o.bodies?.()??[],ground:(x,z)=>scene?cameraGround.heightAt(scene,x,z):null,solid:(from,dir,far)=>{
      ray.camera=this.camera;ray.near=0;ray.far=far;ray.ray.origin.fromArray(from);ray.ray.direction.fromArray(dir);
      // only the objects this piece of a ray can come to
      met.length=0;for(const {o,balls} of roots)if(!balls||comesTo(balls,from,dir,far))met.push(o);
      let first=Infinity;RAYS.under(met,ray,hides,h=>{if(h.distance<first&&shown(h.object))first=h.distance;});return first===Infinity?null:first;}};
    return {world,ready};
  }
  /** #892: a touch tap on the ground while following: take the camera (Free) and glide the pivot to the tapped point. */
  flyToGround(e: { clientX: number; clientY: number }): boolean {
    if (this.enabledNow() === false) return false;
    const point = this.pickPoint(e.clientX, e.clientY);
    if (!point) return false;
    this.o.takeOver();
    this.flyTo(point);
    return true;
  }
  /** Glide the pivot to `point`, coming in to a comfortable distance (6–16 m) at the same angle. */
  frameSubject(center:THREE.Vector3,boundingRadius:number){
    const vfov=this.camera.fov*Math.PI/180,hfov=2*Math.atan(Math.tan(vfov/2)*this.camera.aspect);
    const half=Math.max(.05,Math.min(vfov,hfov)/2),radius=Number.isFinite(boundingRadius)?Math.max(.1,boundingRadius):1;
    this.flyTo(center,Math.max(6,radius/Math.sin(half)*1.15));
  }
  /** A flight leaves along the view: the pivot moves onto the gaze, at its distance, and the head offset is gone. */
  private leaveAlongGaze(){
    const c=this.adopt(),eye=this.camera.position,d=eye.distanceTo(this.pivot);
    if(this.lookActive()){this.pivot.copy(eye).addScaledVector(this.camera.getWorldDirection(new THREE.Vector3()),d);this.write(c);}
    this.look={yaw:0,pitch:0};this.held=null;this.lend(c);
  }
  /** #10950: to this eye and view, `place` the pivot from the first frame (OrbitControls would push an eye back from a nearer one than
   *  NEAR_LIMIT). `lead`: camera/landing.ts, wayThere; `toward`: before a dip the eye goes on to that point, which it
   *  sees; `way`: through an open door (#10951). With reduced motion at once. */
  flyToShot(to:Landing,place:THREE.Vector3,lead:number|null=1,toward:THREE.Vector3|null=null,way:Way|null=null){
    this.leaveAlongGaze();const c=this.adopt(),eye=new THREE.Vector3(...to.eye),from=this.camera.position.clone(),d=this.camera.getWorldDirection(new THREE.Vector3()),off=place.clone().sub(eye);this.stopGlide(c);
    if(off.length()<NEAR_LIMIT+.01)off.copy(off.length()<.1?gazeFrom(to.yaw,to.pitch):off).setLength(NEAR_LIMIT+.01);
    if(way)lead=1;const on=lead===null&&toward?Math.max(0,from.distanceTo(toward)-APPROACH_STOP):0,via=on>.5?from.clone().lerp(toward!,on/from.distanceTo(toward!)).toArray():undefined,dark=via?APPROACH_SECONDS:DIP_DARK;
    const seconds=this.o.reducedMotion?.()?1e-6:lead===null?DIP_SECONDS-DIP_DARK+dark:way?flightSeconds(way.metres)+inside!.turnSeconds(way,this.heading(),to.yaw):flightSeconds(from.distanceTo(eye)),toT=eye.clone().add(off);
    this.flight={fromT:toT,toT,fromP:from,toP:eye,t:0,seconds,land:{from:{yaw:this.heading(),pitch:pitchOf(d)},to,lead:this.o.reducedMotion?.()?1:lead,via,dark,way:way??undefined,look:way?Math.max(0,inside!.gateAt(way)-LAST_LOOK/seconds):undefined}};this.markerAge=0;
  }
  /** #12052: to a view of `place` that `choose` finds in the drawn world. Who follows a Soul, or moved the view themselves a moment ago,
   *  keeps their picture, also when they do so before the view is found; so does who looks on where the place is in view already (`seen`).
   *  Broadcast shows it for `SHOWN` seconds and goes on by itself (they don't run while `hold`: something lies over the picture), unless
   *  the viewer takes the camera meanwhile. False: it stays. None found: it stays too. */
  flyToFound(place:THREE.Vector3,choose:(world:LandingWorld,eye:V3)=>Landing|null,{seen=false,hold}:{seen?:boolean;hold?:()=>boolean}={}):boolean{
    const mode=this.o.mode(),stays=()=>this.o.mode()!==mode||mode==='follow'||mode==='manual'&&(seen||this.sinceHand<HAND);if(stays())return false;
    const {world,ready}=this.landingWorld(place),eye=this.camera.position.toArray(),next=choosing(world,w=>{const to=choose(w,eye);return to&&{to,lead:wayThere(w,eye,to.eye)};},CHOOSE_MS,ready,CHOOSE_LIMIT);
    this.finding=()=>{const at=stays()?{chosen:null}:next();if(!at)return;this.finding=null;if(!at.chosen)return;
      const back=mode==='broadcast'||!!this.showing;this.o.takeOver();this.flyToShot(at.chosen.to,place,at.chosen.lead);this.showing=back?{left:SHOWN,hold}:null;};return true;
  }
  private finding:(()=>void)|null=null;
  private showing:{left:number;hold?:()=>boolean}|null=null;
  /** Seconds since the viewer's own hand (a drag, the wheel, a key, a stick) moved the view, and the view as the last frame left it. */
  private sinceHand=Infinity;private leftView:number[]=[];
  private watchHand(dt:number){
    const now=[...this.camera.position.toArray(),...this.camera.getWorldDirection(new THREE.Vector3()).multiplyScalar(5).toArray()],was=this.leftView;this.leftView=now;
    this.sinceHand=this.o.mode()==='manual'&&!this.flight&&this.wasMine&&was.some((v,i)=>Math.abs(v-now[i])>.02)?0:this.sinceHand+dt;this.wasMine=this.o.mode()==='manual'&&!this.flight;
  }
  private wasMine=false;
  private show(dt:number){
    if(this.o.mode()!=='manual'||!this.sinceHand)this.showing=null;const s=this.showing;if(!s||this.flight||s.hold?.()||(s.left-=dt)>0)return;
    this.showing=null;this.o.resume?.();
  }
  /** One frame of a landing: the eye on its way, the view its own (never aimed at a moving pivot, which whips). Through a
   *  door the eye may pass what it will turn round, so there the pivot goes along with it. */
  private stepLanding(f:NonNullable<typeof this.flight>,land:Land){
    // the door may have shut, or somebody stepped into it, since the way was chosen: then the short dark, from here
    if(land.way&&land.look!==undefined&&f.t>=land.look&&!this.o.reducedMotion?.()){const t=land.look;land.look=undefined;const {world,ready}=this.landingWorld(f.toP);ready(CHOOSE_MS);if(!inside!.stillOpen(world,land.way,t)){this.flyToShot(land.to,f.toT,null);return;}}
    const dark=land.dark??DIP_DARK,now=f.t*(f.seconds??DIP_SECONDS),far=land.lead===null?now>=dark-1e-9?1:0:null,on=land.way&&inside!.onWay(land.way,land.from,land.to,f.t),view=on??viewAlong(land.from,land.to,far??f.t),eye=this.camera.position;
    eye.fromArray(on?on.eye as V3:far===null?along(f.fromP.toArray(),f.toP.toArray(),f.t,land.lead!):far?f.toP.toArray():land.via?f.fromP.clone().lerp(new THREE.Vector3(...land.via),(now/dark)**2).toArray():f.fromP.toArray());
    this.camera.up.set(0,1,0);this.camera.lookAt(eye.clone().add(gazeFrom(view.yaw,Math.max(-STRAIGHT,Math.min(STRAIGHT,view.pitch)))));this.pivot.copy(f.toT);if(on)this.pivot.sub(f.toP).add(eye);this.keepView();
    if(far!==null)this.dim(far?(now-dark)/(DIP_SECONDS-DIP_DARK):Math.min(1,(dark-now)/DIP_DARK));
  }
  /** The picture's light, 0 to 1. */
  private dim(light:number){if(light>=1&&!this.dimmed)return;this.dimmed=light<1;this.canvas.style.filter=this.dimmed?`brightness(${Math.max(0,light).toFixed(3)})`:'';}
  /** #8151: your camera to `point` from `cameraDistance`, at the same angle (God Mode's flights: a fresh build, a ticket's
   *  Go there). Its own pivot moves with it, so the gaze ends on the point. */
  takeAndFlyTo(point:THREE.Vector3,cameraDistance:number){this.o.takeOver();this.flyTo(point,cameraDistance);}
  flyTo(point: THREE.Vector3,cameraDistance?:number) {
    this.leaveAlongGaze();const offset = this.camera.position.clone().sub(this.pivot);
    const distance=cameraDistance!==undefined&&Number.isFinite(cameraDistance)?Math.max(6,cameraDistance):Math.min(16,Math.max(6,offset.length()));
    if(offset.lengthSq()<1e-6)offset.set(1,.7,1);
    offset.setLength(distance);
    this.flight = { fromT: this.pivot.clone(), toT: point.clone(), fromP: this.camera.position.clone(), toP: point.clone().add(offset), t: 0 };
    this.markerAge = 0;
  }

  /** Per frame, before controls.update(). Returns true when it moved the camera. */
  update(seconds: number): boolean {
    const dt = Number.isFinite(seconds) ? Math.max(0, Math.min(.1, seconds)) : 0;
    if(this.leftAt!==null)this.lifted+=this.camera.position.y-this.leftAt;
    if(this.flight?.land&&(this.o.mode()!=='manual'||this.written&&(this.camera.position.distanceTo(this.written.eye)>.01||this.o.controls().target.distanceTo(this.written.target)>.01))){this.flight=this.showing=null;this.sinceHand=0;}  // #10950: Follow, Broadcast, the overview or a framing took the view
    this.aimed=!!this.flight&&!this.flight.land;if(!this.flight&&this.dimmed)this.dim(1);const mode=this.o.mode();let c=this.adopt();const pivot=this.pivot;
    let changed = false;this.watchHand(dt);if(this.showing)this.show(dt);if(!this.flight)this.finding?.();
    if (mode !== 'manual') { if (this.lookActive()) this.look = { yaw: 0, pitch: 0 }; }
    else if (this.pressed && this.enabledNow() !== false) { const at = this.pressed; this.pressed = null; this.pivotAt(at.x, at.y); }  // the drag took Broadcast over
    if (this.flight) {
      let f = this.flight; f.t = Math.min(1, f.t + dt / (f.seconds ?? FLY_SECONDS));
      const go=f.land?.seek?.();if(go){go();f=this.flight;f.t=Math.min(1,dt/(f.seconds??FLY_SECONDS));}
      if (f.land) { this.stepLanding(f, f.land); f = this.flight ?? f; }
      else { const k = f.t * f.t * (3 - 2 * f.t); pivot.lerpVectors(f.fromT, f.toT, k); this.camera.position.lerpVectors(f.fromP, f.toP, k); this.camera.lookAt(pivot); }
      this.markerAge = 0; changed = true;
      if (f.t >= 1) { this.flight = null; this.dim(1); this.o.arrived?.(); }
    }
    if(this.zoomLog&&mode==='manual'&&this.enabledNow()!==false&&!this.flight)changed=this.stepZoom(dt,pivot)||changed;
    if((this.walking||this.riseBy)&&(mode!=='manual'||this.enabledNow()===false)){this.stick={forward:0,right:0};this.riseBy=0;}
    const direction=manualDirection(this.keys),turn=manualTurn(this.keys,dt);
    const asked=!!(direction.forward||direction.right||direction.up)||this.walking||!!this.riseBy;
    // #10724: what is left of a movement never outlives your camera: a flight, Follow or Broadcast ends it, and it never takes them over
    if(this.enabledNow()===false||(!asked&&(mode!=='manual'||this.flight)))this.glide.stop();
    const moving=dt>0&&(asked||this.glide.moving);if(!moving&&dt>0){this.heightSpeed.reset();this.indoorFloor.reset();this.lifted=0;}
    this.moving=moving&&this.enabledNow()!==false;
    if((moving||turn.yaw||turn.pitch)&&this.enabledNow()!==false){
      const movement=moving?this.moveStep(direction,dt):{forward:0,right:0,up:0};
      c=this.startManualInput();
      const forward=this.camera.getWorldDirection(new THREE.Vector3());forward.y=0;
      if(forward.lengthSq()<1e-8)forward.set(0,0,-1);else forward.normalize();
      const right=new THREE.Vector3().crossVectors(forward,new THREE.Vector3(0,1,0));
      const delta=forward.multiplyScalar(movement.forward).addScaledVector(right,movement.right);delta.y=movement.up;
      this.camera.position.add(delta);pivot.add(delta);this.write(c);
      this.turnHead(turn.yaw,turn.pitch);
      this.markerAge=0;changed=true;
    }else{if(!this.rightHeld&&!this.touchHeld)this.manualInput=false;}
    if(mode==='manual'&&this.enabledNow()!==false&&!this.flight)changed=this.keepPivotInBounds(pivot)||changed;
    this.markerAge += dt;
    const fade = this.dragging ? 1 : Math.max(0, 1 - this.markerAge / MARKER_SECONDS);
    this.material.opacity = .85 * fade; this.marker.visible = fade > 0 && mode === 'manual';
    if (this.marker.visible) {
      const scale = Math.max(.5, this.camera.position.distanceTo(pivot) * .035);
      this.marker.position.copy(pivot).add(new THREE.Vector3(0, .04, 0)); this.marker.scale.setScalar(scale);
    }
    this.write(c); this.leftAt = this.camera.position.y; if (mode === 'manual' && this.applyLook()) changed = true; this.lend(c);
    // Diagnostics for proofs/tests (read-only): where the camera and its pivot are.
    (globalThis as { __soulsCamera?: unknown }).__soulsCamera = { p: this.camera.position.toArray().map(v => +v.toFixed(2)), pivot: pivot.toArray().map(v => +v.toFixed(2)), look: [+this.look.yaw.toFixed(3), +this.look.pitch.toFixed(3)], marker: this.marker.visible, far: this.farLimit() };
    return changed;
  }
  private landUnderEye(){const p=this.camera.position,scene=this.o.scene();return scene?cameraGround.heightAt(scene,p.x,p.z):null;}
  /** #10724: the ground the page keeps the eye above (CameraGroundClamp.apply): under it or 1.5 m ahead, the higher. Counting only
   * the one under it, an eye lifted in front of a cliff would be high over the land for those 1.5 m, and surge. */
  private groundToClear(){
    const p=this.camera.position,scene=this.o.scene(),under=this.landUnderEye(),d=this.camera.getWorldDirection(new THREE.Vector3());d.y=0;if(!scene||d.lengthSq()<=1e-6)return under;
    d.normalize();const ahead=cameraGround.heightAt(scene,p.x+d.x*1.5,p.z+d.z*1.5);return under===null?ahead:ahead===null?under:Math.max(under,ahead);
  }
  /** #10724: the first thing straight above or below the eye. A large mesh whose triangle cells are not made yet: not known. */
  private columnRay:ColumnRay=(up,far)=>{
    const p=this.camera.position,at=this.o.columnAt?.(p.x,p.z);if(!at?.length)return null;
    const ray=this.columnCaster;ray.camera=this.camera;ray.near=0;ray.far=far;ray.ray.origin.copy(p);ray.ray.direction.set(0,up?1:-1,0);
    if(!RAYS.ready(at,ray,2))return undefined;
    let first=Infinity;RAYS.under(at,ray,stands,h=>{first=Math.min(first,h.distance);});return first===Infinity?null:first;
  };
  /** #10724: this frame's metres for the keys, the stick and the two-finger rise. */
  private moveStep(direction:{forward:number;right:number;up:number},dt:number){
    const y=this.camera.position.y,land=this.groundToClear(),speedAt=this.heightSpeed.frame(y,this.indoorFloor.ground(y,land,dt,this.columnRay),dt,this.lifted);this.lifted=0;
    const move=this.glide.step(moveWish(direction,GEARS[manualGear(this.keys)],this.stick),dt,speedAt);
    if(this.riseBy){const left=this.riseBy*Math.exp(-dt/KEY_EASE),rest=Math.abs(left)<1e-3?0:left;move.up+=this.riseBy-rest;this.riseBy=rest;}
    if(move.up<0&&land!==null)move.up=Math.max(move.up,Math.min(0,land+CAMERA_GROUND_MARGIN-y));  // held at the ground, down does not drag the pivot under it (which tilted the view)
    return move;
  }
  /** Two-finger rise: 1 near the ground, one more for every RISE_HEIGHT metres. */
  private riseScale(){return 1+Math.max(0,Math.min(SPEED_TOP_HEIGHT,this.camera.position.y-(this.landUnderEye()??0))-CAMERA_GROUND_MARGIN)/RISE_HEIGHT;}
  /** One frame of the eased wheel zoom: scale the eye's distance to the anchor, the pivot with it (the view does not turn). Stops at the
   * near/far limits and where the eye would come within the ground margin, rather than lifting and re-aiming it. Toward a stand-in
   * (standIn) the wheel takes the eye and the pivot on together along the cursor's ray, every notch as far as the first, to the edge the eye may reach. */
  private stepZoom(dt:number,target:THREE.Vector3):boolean{
    let take=Math.abs(this.zoomLog)<1e-3?this.zoomLog:this.zoomLog*(1-Math.exp(-dt/ZOOM_EASE));
    if(!take||!Number.isFinite(take))return false;
    const anchor=this.zoomAnchorPoint(target);if(!anchor)return false;
    const eye=this.camera.position,d=eye.distanceTo(target);
    if(d<1e-6){this.stopZoom();return false;}
    const far=this.farLimit();
    if(take>0&&d*Math.exp(take)>far){take=Math.max(0,Math.log(far/d));this.zoomLog=take;}
    const on=take<0&&this.wheeled&&this.standIn>0,ray=target.clone().sub(eye).multiplyScalar(Math.max(SKY_PACE_DISTANCE,d)/d);
    if(!on&&take<0&&d*Math.exp(take)<NEAR_LIMIT){take=Math.min(0,Math.log(NEAR_LIMIT/d));this.zoomLog=take;}
    const ahead=this.camera.getWorldDirection(new THREE.Vector3());ahead.y=0;
    if(ahead.lengthSq()>1e-8)ahead.normalize();
    const at=(k:number)=>on?eye.clone().addScaledVector(ray,-k):anchor.clone().addScaledVector(eye.clone().sub(anchor),Math.exp(k));
    const clear=(q:THREE.Vector3)=>this.clearOfGround(q,ahead,.05);
    let next=at(take);
    if(next.y<eye.y&&!clear(next)){
      let lo=0,hi=1;for(let i=0;i<10;i++){const m=(lo+hi)/2;if(clear(at(take*m)))lo=m;else hi=m;}
      take*=lo;next=at(take);this.zoomLog=take;
    }
    if(on&&(!this.pivotInBounds(next)||next.y>Math.max(eye.y,far))){this.stopZoom();return false;}
    this.zoomLog-=take;if(Math.abs(this.zoomLog)<1e-4)this.stopZoom();
    if(!take)return false;
    if(on){
      const step=next.clone().sub(eye);target.add(step);this.standIn-=step.length();
      if(this.standIn<=0)this.zoomAnchor=null;else anchor.add(step);
    }else target.sub(anchor).multiplyScalar(Math.exp(take)).add(anchor);
    eye.copy(next);this.camera.updateMatrixWorld();
    this.markerAge=0;return true;
  }
  /** The zoom's fixed point: the first thing under the cursor (withinReach), which becomes the pivot. Null: a large model there has
   * no triangle cells yet; they are made CELLS_MS a frame, and the wheel's steps wait for them (the resting mouse mostly has: WorldHover), but
   * CELLS_FRAMES frames at most: a mesh that changes every frame never has any. Then the box round such a
   * mesh stands in for it: the eye stops before it, never goes through. */
  private zoomAnchorPoint(target:THREE.Vector3):THREE.Vector3|null{
    if(!this.zoomAnchor){
      const at=this.zoomAt;let ready=true;if(at&&this.zoomWaited<CELLS_FRAMES){this.camera.updateMatrixWorld();if(!RAYS.ready(this.o.pickRoots(),this.pointerRay(at.x,at.y),CELLS_MS)){this.zoomWaited++;return null;}this.zoomWaited=0;}else ready=false;
      this.standIn=0;if(at)this.pivotAt(at.x,at.y,true,!ready);this.zoomAnchor=target.clone();
    }
    return this.zoomAnchor;
  }
  /** A lost-camera guard: pan/WASD/zoom keep the eye within one far-zoom limit (farLimit, 320-1,400 m) of the map's
   * ground rectangle; the pivot moves with it. #660: it used to clamp the pivot 60 m (or a quarter map) out, an invisible
   * wall that WASD hit near the edge of what is drawn, sooner the farther ahead the pivot sat. It reads the eye, so a far
   * pivot (a click near the horizon) never moves the camera by itself. */
  private keepPivotInBounds(target:THREE.Vector3):boolean{
    const e=this.o.extent?.();if(!e||!e.every(Number.isFinite))return false;
    const m=farLimit(e),eye=this.camera.position;
    const x=Math.max(e[0]-m,Math.min(e[2]+m,eye.x)),z=Math.max(e[1]-m,Math.min(e[3]+m,eye.z));
    if(x===eye.x&&z===eye.z)return false;
    target.x+=x-eye.x;target.z+=z-eye.z;eye.x=x;eye.z=z;return true;
  }
  /** #891: where a finished touch look may put the pivot: the eye guard's own rectangle (the map's ground rectangle plus
   * farLimit, keepPivotInBounds #660; null when the map is unknown), so wherever the eye can walk a touch look commits. */
  private pivotRect():[number,number,number,number]|null{
    const e=this.o.extent?.();if(!e||!e.every(Number.isFinite))return null;
    const m=farLimit(e);return [e[0]-m,e[1]-m,e[2]+m,e[3]+m];
  }
  private pivotInBounds(p:THREE.Vector3){const r=this.pivotRect();return !r||(p.x>=r[0]&&p.x<=r[2]&&p.z>=r[1]&&p.z<=r[3]);}
  release(){this.clearInput();this.flight=this.finding=this.showing=null;}
  dispose() {
    this.clearInput(); this.dim(1);
    for (const [t, name, cb, opt] of this.listeners) t.removeEventListener(name, cb, opt);
    this.listeners = [];
    this.boundControls?.removeEventListener('start', this.onStart); this.boundControls?.removeEventListener('end', this.onEnd); this.boundControls?.removeEventListener('change', this.onChange);
    if (this.boundControls?.object === this.orbiter) { this.boundControls.object = this.camera; this.boundControls.rotateSpeed = 1; }
    this.marker.removeFromParent(); this.ring.geometry.dispose(); this.dot.geometry.dispose(); this.material.dispose();
  }
}
