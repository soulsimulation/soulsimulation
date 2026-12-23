// #9594: glass follows the viewing angle. The values, and what they do, are in ../glass-film.ts.
import { glassFilm, registerGlassFilm } from '../glass-film.ts';
export const glass = { ...glassFilm };
registerGlassFilm('glass', 200, (record) => record.glass);
