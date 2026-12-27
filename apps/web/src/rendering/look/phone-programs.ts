// #11010: where the new look is off, the page's pictures do not wait for shader programs. three holds the page in the first draw with each
// new one, on a phone 0.2 to 0.7 s a program. The new look keeps that away by itself (first-picture.ts); this does it for a phone and for a
// computer without that look: behind the card a draw whose program is not ready is left out and the driver makes them side by side, the card
// goes with the first whole picture, and what comes new after it, or is seen for the first time after a cut, appears when its program is
// there. A chunk of its own: page code imports it with `import()`.
import * as THREE from 'three';
import { cardGone, whenMarked } from '../../arrival-marks.ts';
import { FirstPicture, linkRest } from './first-picture.ts';

/** So long at most the card waits for programs, as long as it waited for the linking of the whole scene (`compileSceneAsync`). Then the page
 *  waits for what is missing, as three does, and the card goes with that picture. */
export const CARD_WAITS_MS = 3000;
/** A computer is given more: drawn all at once after three seconds, a town's first picture kept the graphics process busy for 1.4 s more, just after
 *  the card. And its Souls are dressed behind the card, one in a frame, once that picture is there; a phone brings them after it. */
export const ON_A_COMPUTER = { longest: 8000, through: true, dressMs: 1000 };
/** The camera cut when it is so far away in the next frame, or looks more than 60° elsewhere: nobody flies like that. */
const CUT_M = 8, CUT_COS = 0.5;

export class PhonePrograms {
  private readonly first: FirstPicture; private readonly dressMs: number;
  private readonly renderer: THREE.WebGLRenderer; private readonly scene: THREE.Scene; private readonly camera: THREE.Camera; private readonly sun: () => THREE.Object3D | null | undefined;
  private on = false; private readonly was = new THREE.Vector3(NaN); private readonly wasTo = new THREE.Vector3(); private readonly to = new THREE.Vector3();
  /** `sun`: whose shadow map of still things is kept between frames (SunShadowCache.ts). `longest`, `through`: see FirstPicture; `dressMs`: so long
   *  at most the card stays after the first whole picture for Souls who are still plain markers. */
  constructor(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, sun: () => THREE.Object3D | null | undefined = () => null, { longest = CARD_WAITS_MS, through = false, dressMs = 0 } = {}) { this.first = new FirstPicture(longest, through); this.dressMs = dressMs; this.renderer = renderer; this.scene = scene; this.camera = camera; this.sun = sun; }

  /** Behind the card, once the near world stands. True: the frames ask for their programs themselves and nobody need link the scene; the
   *  card waits while `waiting`. False: this browser cannot tell whether a program is ready, link the scene as ever. */
  start(): boolean {
    if (!this.first.attach(this.renderer) || !this.first.start()) return false;
    this.again(false); return this.on = true;
  }
  /** The first picture is not whole yet. */
  get waiting(): boolean { return this.on && this.first.waiting; }
  /** The card stays: for the first whole picture, and then a moment for the figures of Souls who are still plain markers (`plain` of them). */
  holds(plain: number): boolean {
    if (this.waiting) return true; if (!this.on || this.dressed) return false;
    if (plain && this.behindCard) return true; this.dressed = true; return false;
  }
  /** The card is still up for the first picture or for its Souls. Never once it is gone, whatever took it away. */
  private get behindCard(): boolean { return this.on && !cardGone(Infinity) && (this.waiting || !this.dressed && performance.now() - this.whole < this.dressMs); }
  /** So many bodies a frame may build. One, or the picture stands still for a moment; where the card waits for them (`dressMs`) more behind it,
   *  nobody sees that: twelve Souls held it for a quarter of a second. */
  get bodies(): number { return this.dressMs && this.behindCard ? 4 : 1; }
  /** The page took its view from the director, at `now`. */
  viewed(now: number) { this.viewAt = this.behindCard ? now : null; }
  /** Does the view stay as it is? Behind the card the first one does: nobody sees another, and it would have to be waited for from the
   *  beginning. The director's clock stands still meanwhile (`stood`, ms in all), or the next cut came right after the card. */
  stays(now: number): boolean {
    if (this.viewAt === null) return false; this.stood += now - this.viewAt; this.viewAt = this.behindCard ? now : null; return this.viewAt !== null;
  }
  stood = 0; private viewAt: number | null = null; private whole = 0; private dressed = false;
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
  after() { if (this.on && this.first.over(this.again)) { this.whole = performance.now(); this.rest(); } }
  dispose() { this.on = false; this.first.detach(); }

  /** Some shadows have no program yet: they are drawn again in the next frame, those of still things too when `anew`. */
  private readonly again = (anew: boolean) => {
    this.renderer.shadowMap.needsUpdate = true; const still = this.sun()?.userData;
    if (anew && still) still.stillChanged = ((still.stillChanged as number | undefined) ?? 0) + 1;
  };
  /** What the first picture did not show: linked one after another beside the page, the nearest first, or turning round would hold it. */
  private rest() { void whenMarked('card-done').then(() => this.on ? linkRest(this.renderer, this.scene, this.camera, () => {}, () => this.on) : undefined).catch((e: unknown) => { console.warn('programs: what was out of the picture is linked when it is drawn:', e); }); }
}
