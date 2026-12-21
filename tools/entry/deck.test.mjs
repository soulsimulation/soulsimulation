// #9129: the deck face of an entry, and a deck's text read ahead of sending: its slides, its picture lines, each
// refusal by name.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as F from './format.mjs';
import {textFacesOf} from './look.mjs';
import {DECK, pictureIds, readDeck} from './deck.mjs';

const kind = name => JSON.parse(readFileSync(fileURLToPath(new URL(`../../content/kinds/${name}.json`, import.meta.url)), 'utf8'));
const refused = (entry, path, name) => {
  const errors = F.validateEntry(entry);
  assert.ok(errors.some(e => e.path === path && e.reason.startsWith(`${name}:`)), `expected ${name} at ${path}, got ${JSON.stringify(errors)}`);
};
const lecture = () => kind('hall/screen_lecture');
const face = e => e.looks.shape.faces[0];

test('#9129: a face shows one slide of a deck: a text field and the count field that says which', () => {
  assert.deepEqual(F.validateEntry(lecture()), []);
  assert.deepEqual(face(lecture()).shows, {field: 'slide', slide: 'shown'});
  assert.deepEqual(textFacesOf(lecture()).map(f => f.shows), ['slide'], 'its words are kept under the deck\'s field');
  const e = lecture();
  // every form that changes which slide is shown is the speaker\'s
  for (const f of ['prepare_deck', 'next_slide', 'previous_slide', 'clear_deck']) assert.deepEqual(e.forms[f].who, {link: 'speaker'}, f);
  assert.equal(e.state.shown.max, DECK.slides);
});

test('#9129: a deck face naming no text field, no count field, a count for another audience, or two counts is refused by name', () => {
  const none = lecture(); face(none).shows.field = 'phase';
  refused(none, 'looks.shape.faces.0.shows.field', 'kind.face-field-not-text');
  const missing = lecture(); face(missing).shows.slide = 'page_number';
  refused(missing, 'looks.shape.faces.0.shows.slide', 'kind.face-no-slide-field');
  const wrong = lecture(); face(wrong).shows.slide = 'phase';
  refused(wrong, 'looks.shape.faces.0.shows.slide', 'kind.face-slide-not-count');
  const hidden = lecture(); hidden.state.shown.audience = {rule: 'linked', link: 'speaker'};
  refused(hidden, 'looks.shape.faces.0.shows.slide', 'kind.face-slide-audience');
  const two = lecture(); two.looks.shape.faces.push({...face(two), shows: {field: 'slide', slide: 'slides_left'}});
  refused(two, 'looks.shape.faces.1.shows.slide', 'kind.face-slide-differs');
  const extra = lecture(); face(extra).shows.else = 'slide';
  assert.ok(F.validateEntry(extra).length > 0, 'a deck face takes field and slide only');
});

test('#9129: a deck is read ahead of sending: its slides in order, a picture line by its id; what is wrong is refused by name', () => {
  const text = 'Tides\nTwice a day\n---\nSprings\npicture: colour_study\nThe moon and sun in line\n---\nNeaps | picture: picture:soul_mark\n---\nQuestions';
  const ok = readDeck(text, {stated: 4});
  assert.deepEqual(ok.refused, []);
  assert.deepEqual(ok.slides, [
    {title: 'Tides', lines: ['Twice a day']},
    {title: 'Springs', lines: ['The moon and sun in line'], picture: 'picture:colour_study'},
    {title: 'Neaps', lines: [], picture: 'picture:soul_mark'},
    {title: 'Questions', lines: []},
  ]);
  assert.ok(pictureIds().includes('picture:colour_study'));
  const names = (t, o) => readDeck(t, o).refused.map(r => r.name);
  // an unknown picture id is refused by name, and the refusal names the slide and the ids there are
  const unknown = readDeck('A\n---\nB\npicture: sunrise', {stated: 2});
  assert.deepEqual(unknown.refused.map(r => [r.name, r.slide]), [['deck.picture-unknown', 2]]);
  assert.match(unknown.refused[0].detail, /"sunrise".*picture:colour_study/);
  assert.equal(unknown.slides[1].picture, undefined);
  assert.deepEqual(names('A\npicture: https://example.com/a.png'), ['deck.picture-unknown'], 'an address is no id');
  assert.deepEqual(names('A\npicture: colour_study\npicture: soul_mark'), ['deck.picture-twice']);
  assert.deepEqual(names(text, {stated: 5}), ['deck.count-differs']);
  assert.deepEqual(names(' \n---\n'), ['deck.empty']);
  assert.deepEqual(names(Array.from({length: 11}, (_, i) => `S${i}`).join('\n---\n')), ['deck.too-many-slides']);
  assert.deepEqual(names(`A\n${'x'.repeat(2000)}`), ['deck.too-long']);
  // ten slides of a title and three lines fit the bytes a text may have
  const ten = Array.from({length: 10}, (_, i) => `Slide ${i + 1}: a title of some words\nA first line of the usual length\nA second one\nAnd a third`).join('\n---\n');
  assert.deepEqual(names(ten, {stated: 10}), []);
});
