// #11010: a phone's pictures do not wait for shader programs. three holds the page in the first draw with each new one, on a phone 0.2 to
// 0.7 s a program. The new look keeps that away from desktops (first-picture.ts); this does it for a phone, whose look is off: behind the
// card a draw whose program is not ready is left out and the driver makes them side by side, the card goes with the first whole picture,
// and what comes new after it, or is seen for the first time after a cut, appears when its program is there. A chunk of its own: page code imports it with `import()`, on phones only.
import * as THREE from 'three';
import { whenMarked } from '../../arrival-marks.ts';
import { pageWorldId } from '../../inline-config.ts';
import { browserQuality } from '../../quality-tier.ts';
import { lookHere } from './first-names.ts';
import { FirstPicture, linkRest } from './first-picture.ts';
import { ProgramsAhead } from './programs-ahead.ts';

/** So long at most the card waits for programs, as long as it waited for the linking of the whole scene (`compileSceneAsync`). Then the page
 *  waits for what is missing, as three does, and the card goes with that picture. */
export const CARD_WAITS_MS = 3000;
/** The new look comes to this page (LookSwitch asks the same): it puts its own on every material before the first link, so what was asked for
 *  ahead would be made twice, and `start` is not called. */
const dressed = (): boolean => typeof location !== 'undefined' && lookHere(pageWorldId ?? '', browserQuality().tier, location.search) !== null;
/** The camera cut when it is so far away in the next frame, or looks more than 60° elsewhere: nobody flies like that. */
const CUT_M = 8, CUT_COS = 0.5;

export class PhonePrograms {
  private readonly first = new FirstPicture(CARD_WAITS_MS);
  private readonly renderer: THREE.WebGLRenderer; private readonly scene: THREE.Scene; private readonly camera: THREE.Camera; private readonly sun: () => THREE.Object3D | null | undefined;
  private on = false; private readonly was = new THREE.Vector3(NaN); private readonly wasTo = new THREE.Vector3(); private readonly to = new THREE.Vector3();
  /** `sun`: whose shadow map of still things is kept between frames (SunShadowCache.ts). */
  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, sun: () => THREE.Object3D | null | undefined = () => null, looks: () => boolean = dressed) { this.renderer = renderer; this.scene = scene; this.camera = camera; this.sun = sun;
    const how = typeof location === 'undefined' ? 'draw' : new URLSearchParams(location.search).get('ahead') ?? 'draw', dress = looks(); // TRIAL: ?ahead=no
    if (dress) try { performance.mark('sim:ahead-none-the-look-comes'); } catch { /* none */ }
    if (!dress && this.first.attach(renderer) && how !== 'no') { this.ahead = new ProgramsAhead(renderer, scene, camera); this.ahead.go(); }
  }
  /** Until the near world stands: what comes to stand has its programs made meanwhile, and each is drawn with once. */
  private ahead: ProgramsAhead | null = null;

  /** Behind the card, once the near world stands. True: the frames ask for their programs themselves and nobody need link the scene; the
   *  card waits while `waiting`. False: this browser cannot tell whether a program is ready, link the scene as ever. */
  start(): boolean {
    this.ahead?.stop(); this.ahead = null;
    if (!this.first.attach(this.renderer) || !this.first.start()) return false;
    this.again(false); return this.on = true;
  }
  /** The first picture is not whole yet. */
  get waiting(): boolean { return this.on && this.first.waiting; }
  /** Before a frame is drawn. True: do not draw it, the graphics card is still at the last programs and the card covers the page. */
  before(): boolean {
    if (!this.on) return false; this.first.frame(); if (this.jumped()) this.first.cut(); if (this.first.rest()) return true;
    this.first.drawing(this.scene); return false;
  }
  private jumped(): boolean {
    const { camera, was, wasTo, to } = this; to.set(0, 0, -1).applyQuaternion(camera.quaternion);
    const cut = was.distanceTo(camera.position) > CUT_M || to.dot(wasTo) < CUT_COS && !Number.isNaN(was.x); was.copy(camera.position); wasTo.copy(to); return cut;
  }
  /** After a frame that was drawn. */
  after() { if (this.on && this.first.over(this.again)) this.rest(); }
  dispose() { this.ahead?.stop(); this.ahead = null; this.on = false; this.first.detach(); }

  /** Some shadows have no program yet: they are drawn again in the next frame, those of still things too when `anew`. */
  private readonly again = (anew: boolean) => {
    this.renderer.shadowMap.needsUpdate = true; const still = this.sun()?.userData;
    if (anew && still) still.stillChanged = ((still.stillChanged as number | undefined) ?? 0) + 1;
  };
  /** What the first picture did not show: linked one after another beside the page, the nearest first, or turning round would hold it. */
  private rest() { void whenMarked('card-done').then(() => this.on ? linkRest(this.renderer, this.scene, this.camera, () => {}, () => this.on) : undefined).catch((e: unknown) => { console.warn('programs: what was out of the picture is linked when it is drawn:', e); }); }
}
