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
