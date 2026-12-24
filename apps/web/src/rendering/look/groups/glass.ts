// #9594: glass follows the viewing angle. The values, and what they do, are in ../glass-film.ts.
// #9597: a shell whose panes carry their colour and thickness has thick coloured glass instead (../pane-glass.ts).
import { glassFilm, isPane, registerGlassFilm } from '../glass-film.ts';
import { paneGlass } from '../pane-glass.ts';
import '../pane-sun.ts'; // #9615
export const glass = { ...glassFilm, ...paneGlass };
registerGlassFilm('glass', 200, (record) => record.glass, isPane);
