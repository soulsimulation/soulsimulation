// The first worlds' drawn land: the captured shore, the authored commons with its paths, meadow and vines, the rowing boat at its dock, and the Mars camp's desert.
// Only a layout that names them draws it (WorldGeometry.ts wantsOldLand), and no world on the new engine has one: a part of its own.
export {parseWorldShore} from './WorldShore.ts';
export {createConnectedNativeShore} from './old-worlds/content/environment/connected-native-shore.ts';
export {createCapturedShoreEnvironment} from './old-worlds/content/environment/captured-shore.ts';
export {shoreBankEdgePositions,SHORE_BANK_EDGE_NAME} from './WorldShoreBankEdges.ts';
export {authoredCommons,commonsFixtureAtRoot} from './WorldCommons.ts';
export {createEdenCommonsEnvironment} from './old-worlds/content/environment/commons.ts';
export {createCommonsPaths} from './old-worlds/content/environment/commons-paths.ts';
export {createCommonsMeadow} from './old-worlds/content/environment/commons-meadow.ts';
export {createPavilionVines} from './old-worlds/content/assets/pavilion-vines.ts';
export {MarsDesert} from './WorldMarsDesert.ts';
export {NativeBoatViews} from './things/native-boat.ts';
