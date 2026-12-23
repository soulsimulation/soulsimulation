// #9595: round glass bodies, clear in the middle and bright at the rim. The same film as panes with values of its own.
import { glassFilm, registerGlassFilm } from '../glass-film.ts';
export const orbs = { ...glassFilm };
registerGlassFilm('orbs', 200, (record) => record.orbs);
