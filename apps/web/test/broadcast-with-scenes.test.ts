// Broadcast as a viewer has it: it follows one scene (camera/one-scene.ts, loaded after the page's first picture). The tests of its rides,
// of pictures with nothing to see and of moves round a group, once more with that piece there.
import { loadScenes } from '../src/camera/scenes-load.ts';

await loadScenes(() => import('../src/camera/scenes.ts'));
await import('./world-broadcast-rider.test.ts');
await import('./broadcast-empty.test.ts');
await import('./broadcast-round.test.ts');
