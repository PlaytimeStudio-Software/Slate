import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import test from 'node:test';
import { fixture, loadFormats } from './helpers/load.mjs';

function render() {
  const slate = loadFormats();
  slate.state = slate.formats.parseFountain(fixture('long.fountain'), slate.formats.emptyProject('Imported'));
  return slate.formats.paginate().pages.map((page) => {
    const lines = [];
    for (const entry of page.entries) {
      while (lines.length < entry.line - 1) lines.push('');
      const { indent, width, align } = entry.settings;
      for (const line of entry.lines) {
        const extra = Math.max(0, width - Array.from(line).length);
        lines.push(' '.repeat(indent + (align === 'right' ? extra : 0)) + line);
      }
    }
    return `=== PAGE ${page.number} (${lines.length} lines) ===\n${lines.join('\n')}\n`;
  }).join('\n');
}

test('pagination matches the golden file', () => {
  const actual = render();
  // UPDATE_GOLDEN=1 npm test rewrites the file after an intended layout change.
  if (process.env.UPDATE_GOLDEN) writeFileSync(new URL('fixtures/long.golden.txt', import.meta.url), actual);
  assert.equal(actual, fixture('long.golden.txt'));
});

test('no page runs past 54 lines', () => {
  for (const count of render().matchAll(/\((\d+) lines\)/g)) assert.ok(Number(count[1]) <= 54);
});

test('page breaks report where a split speech continues', () => {
  const slate = loadFormats();
  slate.state = slate.formats.parseFountain(fixture('long.fountain'), slate.formats.emptyProject('Imported'));
  const { pages, breaks } = slate.formats.paginate();
  assert.equal(breaks.length, pages.length - 1);
  const split = breaks.find((item) => item.more);
  assert.equal(split.contd, "TOM (CONT'D)");
  const page = pages.find((candidate) => candidate.number === split.number);
  const continued = page.entries.find((entry) => entry.index === split.index);
  assert.ok(slate.state.blocks[split.index][1].slice(split.offset).startsWith(continued.lines[0]));
  for (const item of breaks) assert.equal(item.fill, 54 - pages[pages.findIndex((candidate) => candidate.number === item.number) - 1].used);
});

function project(blocks) {
  const slate = loadFormats({ title: 'Test', notes: [], beats: [], blocks });
  return slate.formats;
}

test('a character who speaks again in the same scene is marked continued', () => {
  const formats = project([
    ['Scene Heading', 'INT. ROOM - DAY'], ['Character', 'TOM'], ['Dialogue', 'One.'], ['Action', 'He waits.'],
    ['Character', 'TOM'], ['Dialogue', 'Two.'], ['Character', 'ELLIS'], ['Dialogue', 'Three.'],
    ['Scene Heading', 'INT. HALL - DAY'], ['Character', 'ELLIS'], ['Dialogue', 'Four.']
  ]);
  assert.deepEqual([1, 4, 6, 9].map((index) => formats.autoContd(index)), [false, true, false, false]);
  assert.match(formats.plainText(), /TOM \(CONT'D\)\n {10}Two\./);
});

test('dual dialogue prints side by side', () => {
  const formats = project([
    ['Character', 'TOM'], ['Dialogue', 'Left line.'],
    ['Character', 'ELLIS', null, null, { dual: true }], ['Parenthetical', '(low)'], ['Dialogue', 'Right line.'],
    ['Action', 'They stop.']
  ]);
  assert.deepEqual(formats.plainText().split('\n'), [
    '        TOM                             ELLIS',
    'Left line.                          (low)',
    '                                Right line.',
    '',
    'They stop.'
  ]);
  assert.deepEqual(JSON.parse(JSON.stringify(formats.paginate().duals)), [{ start: 2, end: 4, leftLines: 3, rightLines: 4 }]);
});

test('a parenthetical inside a speech follows the dialogue without a blank line', () => {
  const formats = project([['Character', 'TOM'], ['Dialogue', 'One.'], ['Parenthetical', '(beat)'], ['Dialogue', 'Two.']]);
  assert.deepEqual(formats.plainText().split('\n').map((line) => line.trim()), ['TOM', 'One.', '(beat)', 'Two.']);
});

test('headings and cues export in capitals', () => {
  const slate = loadFormats();
  const state = { title: 'Test', notes: [], beats: [], blocks: [['Scene Heading', 'int. room - day'], ['Character', 'tom'], ['Dialogue', 'Quiet line.']] };
  assert.match(slate.formats.formatFountain(state), /\.INT\. ROOM - DAY\n\n@TOM\nQuiet line\./);
  assert.match(slate.formats.formatFdx(state), /<Text>INT\. ROOM - DAY<\/Text>.*\n.*<Text>TOM<\/Text>.*\n.*<Text>Quiet line\.<\/Text>/);
});
