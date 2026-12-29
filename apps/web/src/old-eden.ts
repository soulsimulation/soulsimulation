// P1 phones: the old Eden expansion (/w/eden's hand-built town: ~460 KB of eden-* builders) loads as its own chunk, only
// for a world that shows it. LiveWorld imports this module dynamically (loadOldEden); nothing else may import it statically.
export {createWorldEdenExpansion,createWorldEdenExpansionInSlices,prebuildEdenLandscape} from './WorldEdenExpansion.ts';
// The town's whole place table (41 KB) comes with it: its timetables' lanterns, the room Explore names, a map's labels.
export {EDEN_VIEWER_PLACES} from './WorldEdenPlaceData.ts';
export {WorldPlaceActivity} from './WorldPlaceActivity.ts';
export {createEdenHouseWindows} from '../../../mars/viewer/app/engine-view/content/assets/eden-expansion-assets/eden-house-windows.ts';
