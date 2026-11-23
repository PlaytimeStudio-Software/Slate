import assert from 'node:assert/strict';
import test from 'node:test';
import { fixture, loadFormats, plain } from './helpers/load.mjs';

const { formats } = loadFormats();
const shape = (project) => plain(project.blocks).map(([type, text, style, , metadata]) => [type, text, style ?? null, metadata ?? null]);
const fountain = () => formats.parseFountain(fixture('sample.fountain'), formats.emptyProject('Imported'));
const fdx = () => formats.parseFdx(fixture('sample.fdx'), formats.emptyProject('Imported'));

test('Fountain import reads the title page and every element', () => {
  const project = fountain();
  assert.equal(project.title, 'Night Ferry');
  assert.deepEqual(plain(project.titlePage), { credit: 'Written by', author: 'Ada Reyes', draftDate: '3 March 2026' });
  assert.deepEqual(shape(project), [
    ['Scene Heading', 'EXT. HARBOR - NIGHT', null, { sceneNumber: '1' }],
    ['Action', 'Rain needles the black water. A ferry horn sounds somewhere in the fog.', null, null],
    ['Character', 'MARA', null, null],
    ['Parenthetical', '(under her breath)', null, null],
    ['Dialogue', 'Last boat.', null, null],
    ['Action', 'She runs.', null, null],
    ['Character', 'JONAH', null, null],
    ['Dialogue', "You're late.", null, null],
    ['Character', 'MARA', null, { dual: true }],
    ['Dialogue', "You're early.", null, null],
    ['Transition', 'CUT TO:', null, null],
    ['Scene Heading', 'BELOW DECK', null, null],
    ['Action', 'A single bulb swings.', null, null],
    ['Action', 'THE END', null, { centered: true }],
    ['Action', '', null, { pageBreak: true }],
    ['Scene Heading', 'INT. WHEELHOUSE - LATER', null, null],
    ['Action', 'The radio hisses.', { bold: true }, null]
  ]);
});

test('Fountain export reads back unchanged', () => {
  const project = fountain();
  const again = formats.parseFountain(formats.formatFountain(project), formats.emptyProject('Imported'));
  assert.deepEqual(shape(again), shape(project));
  assert.deepEqual(plain(again.titlePage), plain(project.titlePage));
  assert.equal(again.title, project.title);
});

test('Final Draft import reads the title page and every element', () => {
  const project = fdx();
  assert.equal(project.title, 'Night Ferry');
  assert.deepEqual(plain(project.titlePage), { credit: 'Written by', author: 'Ada Reyes', contact: '', draftDate: '3 March 2026' });
  const action = 'Rain needles the black water & the pier. A horn sounds.';
  assert.deepEqual(shape(project), [
    ['Scene Heading', 'EXT. HARBOR - NIGHT', null, { sceneNumber: '1' }],
    ['Action', action, null, {
      runs: [{ text: 'Rain needles the black water & the pier. ', style: {} }, { text: 'A horn sounds.', style: { italic: true } }],
      original: action,
      originalStyle: ''
    }],
    ['Character', 'MARA', null, null],
    ['Parenthetical', '(under her breath)', null, null],
    ['Dialogue', 'Last boat.', { bold: true, underline: true }, null],
    ['Character', 'JONAH', null, null],
    ['Dialogue', "You're late.", null, null],
    ['Character', 'MARA', null, { dual: true }],
    ['Dialogue', "You're early.", null, null],
    ['Transition', 'CUT TO:', null, null],
    ['Action', 'THE END', null, { centered: true }]
  ]);
});

test('Final Draft export reads back unchanged', () => {
  const project = fdx();
  const again = formats.parseFdx(formats.formatFdx(project), formats.emptyProject('Imported'));
  assert.deepEqual(shape(again), shape(project));
  assert.deepEqual(plain(again.titlePage), plain(project.titlePage));
  assert.equal(again.title, project.title);
});

test('Final Draft import rejects malformed XML', () => {
  assert.throws(() => formats.parseFdx('<FinalDraft><Content>', formats.emptyProject('Imported')), /Invalid Final Draft XML/);
  assert.throws(() => formats.parseFdx('<Other/>', formats.emptyProject('Imported')), /Invalid Final Draft XML/);
});
