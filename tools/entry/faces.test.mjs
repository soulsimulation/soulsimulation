// #9130: a face shows one of its entry's own text fields, or a text field of the thing its own link names (a display
// that follows a source). Each refusal is by name.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as F from './format.mjs';
import {textFacesOf} from './look.mjs';

const kind = name => JSON.parse(readFileSync(fileURLToPath(new URL(`../../content/kinds/${name}.json`, import.meta.url)), 'utf8'));
const refused = (entry, path, name) => {
  const errors = F.validateEntry(entry);
  assert.ok(errors.some(e => e.path === path && e.reason.startsWith(`${name}:`)), `expected ${name} at ${path}, got ${JSON.stringify(errors)}`);
};
const display = () => kind('signage/wall_display');
const face = e => e.looks.shape.faces[0];

test('#9130: a face that follows a link of most 1 to a thing, for everyone, and a text field, is accepted; the old form is unchanged', () => {
  for (const name of ['signage/wall_display', 'signage/lit_sign', 'signage/projector_screen', 'music/television', 'hall/screen_lecture', 'hall/board'])
    assert.deepEqual(F.validateEntry(kind(name)), [], name);
  assert.deepEqual(face(display()).shows, {link: 'follows', field: 'slide', else: 'words'});
  assert.equal(face(kind('hall/screen_lecture')).shows, 'slide');
  const bare = display(); delete face(bare).shows.else;
  assert.deepEqual(F.validateEntry(bare), [], 'a display with no words of its own');
  // the gallery's def keeps a following face's words under <link>.<field>, the page's key (creator-kinds.ts)
  assert.deepEqual(textFacesOf(display()).map(f => f.shows), ['follows.slide']);
});

test('#9130: a missing link, a link of most above 1, a link not from a thing or not for everyone are refused by name', () => {
  const none = display(); face(none).shows.link = 'watches';
  refused(none, 'looks.shape.faces.0.shows.link', 'kind.face-no-link');
  const many = display(); many.links.follows.most = 2;
  refused(many, 'looks.shape.faces.0.shows.link', 'kind.face-link-many');
  const body = display(); body.links.follows.from = 'body';
  refused(body, 'looks.shape.faces.0.shows.link', 'kind.face-link-not-thing');
  const hidden = display(); hidden.links.follows.audience = {rule: 'creator'};
  refused(hidden, 'looks.shape.faces.0.shows.link', 'kind.face-link-not-public');
  const extra = display(); face(extra).shows.through = 'follows';
  assert.ok(F.validateEntry(extra).some(e => e.path.startsWith('looks.shape.faces.0.shows')), 'an unknown key is refused');
});

test('#9130: a field that is not text is refused by name, its own or the one shown while it follows nothing', () => {
  const lecture = kind('hall/screen_lecture'); face(lecture).shows = 'phase';
  refused(lecture, 'looks.shape.faces.0.shows', 'kind.face-field-not-text');
  const gone = kind('hall/screen_lecture'); face(gone).shows = 'page';
  refused(gone, 'looks.shape.faces.0.shows', 'kind.face-no-field');
  const d = display(); d.state.level = {n: 30, type: 'int', unit: 'count', default: 0, audience: {rule: 'everyone'}}; face(d).shows.else = 'level';
  refused(d, 'looks.shape.faces.0.shows.else', 'kind.face-field-not-text');
  const bad = display(); face(bad).shows.field = 'Slide One';
  assert.ok(F.validateEntry(bad).some(e => e.path === 'looks.shape.faces.0.shows.field'));
});

test('#9130: a display\'s own words are never written while it follows: the form that writes them needs the link unlinked', () => {
  const d = display(); d.forms.show.needs = [];
  refused(d, 'forms.show.needs', 'kind.face-own-while-linked');
  // clearing them is always allowed: it leaves nothing a hidden source's viewer could see
  assert.deepEqual(display().forms.clear.needs, []);
  for (const name of ['signage/projector_screen', 'music/television']) {
    const e = kind(name);
    assert.deepEqual(e.forms.show.needs.map(n => [n.need, n.link]), [['unlinked', 'follows']], name);
  }
});
