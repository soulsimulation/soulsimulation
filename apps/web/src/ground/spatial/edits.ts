// Static design edits are checkpoint data, never mutations of the shared campus.
import type { Level, Link, Obstacle, Surface } from '../../../../../packages/protocol/src/spatial.ts';

/**
 * entity-physics/1 (logged `world-edit` events; packages/engine-mars/src/entity-physics.ts, lane L9): walkable floors,
 * solids, stairs and closed doors derived from the entities of a god-built world, per entity id, plus the extra levels
 * (upper floors) they stand on and the engine asset defs of its fixtures. World-state data like nav/1: every Spatial
 * built for this world (live, restored, rehearsal) agrees, and replay re-derives it from the log alone.
 * Only the levels and the raster bounds are part of the static base (they change rarely: a new floor height, a
 * building beyond the field); floors, solids and links enter as a scene contribution, so an edit patches the grids
 * incrementally (grid.ts updateGrids) instead of re-basing.
 */
export type EntityPhysicsV1 = {
  version: 'entity-physics/1';
  /** Entity-world edit seq of the last applied world-edit. */
  seq: number;
  /** hashOf({levels, byEntity, assets}): the identity of this physics (physicalView). */
  hash: string;
  /** hashOf({levels, bounds}): the part of the static base it changes (worldBaseId). */
  baseKey: string;
  levels: Level[];
  /** Integer raster bounds covering every floor, or null (the source bounds suffice). */
  bounds: [number, number, number, number] | null;
  byEntity: Record<string, { surfaces?: Surface[]; solids?: Obstacle[]; links?: Link[] }>;
  /** Engine AssetDefs (things/catalog/catalog.ts) of god-placed fixtures and items, by asset id; registered into CATALOG on load. */
  assets: Record<string, unknown>;
};

/**
 * nav/1 (logged rules fact `navV1`): extra level-0 walking ground and solid footprints (buildings, water) laid over
 * the source scene. World-state data, so every Spatial built for this world (live, restored, rehearsal) agrees.
 */
export type NavV1 = { version: 'nav/1'; ground: Surface[]; solids: Obstacle[] };

/**
 * upper-floors/1 (logged rules fact `upperFloorsV1`, packages/engine-mars/src/upper-floors.ts): a building's upper floors
 * on an existing world — cropped levels (Level.crop: their grids cover the building only), floor surfaces, solids at their
 * own heights (walls, furniture), stairs (links) from the ground floor up, and the rooms as regions on those levels
 * (Region.placeLevel: the authored floor number the place data uses). World-state data like nav/1.
 */
export type UpperFloorsBuildingV1 = {
  id: string; label: string;
  /** World rectangle [minX, minZ, maxX, maxZ] holding every floor of the building (each level's grid crop). */
  crop: [number, number, number, number];
  levels: { id: number; y: number; label: string; placeLevel: number }[];
  surfaces: Surface[]; solids: Obstacle[]; links: Link[];
  regions: { id: string; label: string; level: number; polygon: [number, number][] }[];
  /** Authored-boundary box ids (world.authoredBoundariesV1) this building opens on its ground floor, e.g. a front-door
   *  wall band: their collision is left out while the building is installed (its own solids stand in for the remains). */
  openings?: string[];
};
export type UpperFloorsV1 = { version: 'upper-floors/1'; buildings: Record<string, UpperFloorsBuildingV1> };

