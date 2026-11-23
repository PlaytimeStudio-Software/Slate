import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { DOMParser } from './xml.mjs';

const source = readFileSync(new URL('../../dist/formats.js', import.meta.url), 'utf8');

export function loadFormats(state = { title: 'Untitled', notes: [], beats: [], blocks: [] }) {
  const element = () => ({ style: {}, append() {} });
  const Slate = { state, register() {}, paragraphId: (index) => Slate.state.blocks[index]?.[3] };
  const window = { Slate };
  const document = {
    currentScript: { src: 'file:///formats.js' },
    head: element(),
    body: element(),
    createElement: element,
    querySelector: element
  };
  vm.runInNewContext(source, { window, document, DOMParser });
  return Slate;
}

export const fixture = (name) => readFileSync(new URL('../fixtures/' + name, import.meta.url), 'utf8');
export const plain = (value) => JSON.parse(JSON.stringify(value));
