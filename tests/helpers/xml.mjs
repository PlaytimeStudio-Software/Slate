const entities = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };

function decode(value) {
  return value.replace(/&(#x[0-9a-f]+|#\d+|\w+);/gi, (match, name) => {
    if (name[0] !== '#') return entities[name] ?? match;
    return String.fromCodePoint(name[1].toLowerCase() === 'x' ? parseInt(name.slice(2), 16) : Number(name.slice(1)));
  });
}

class Element {
  constructor(name, attributes) {
    this.localName = name;
    this.attributes = attributes;
    this.childNodes = [];
  }
  get children() { return this.childNodes.filter((node) => node instanceof Element); }
  get textContent() { return this.childNodes.map((node) => typeof node === 'string' ? node : node.textContent).join(''); }
  getAttribute(name) { return this.attributes.get(name) ?? null; }
  hasAttribute(name) { return this.attributes.has(name); }
}

function parse(source) {
  const root = new Element('#document', new Map());
  const stack = [root];
  const token = /<\?[\s\S]*?\?>|<!--[\s\S]*?-->|<!\[CDATA\[([\s\S]*?)\]\]>|<!DOCTYPE[^>]*>|<\/([\w:.-]+)\s*>|<([\w:.-]+)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>|([^<]+)/g;
  let position = 0;
  for (const match of source.matchAll(token)) {
    if (match.index !== position) throw new Error('Malformed XML');
    position += match[0].length;
    const [, cdata, closing, opening, attributeText, selfClosing, text] = match;
    const parent = stack.at(-1);
    if (cdata !== undefined) parent.childNodes.push(cdata);
    else if (text !== undefined) {
      if (parent !== root) parent.childNodes.push(decode(text));
      else if (text.trim()) throw new Error('Malformed XML');
    } else if (closing) {
      if (stack.length < 2 || parent.localName !== closing) throw new Error('Malformed XML');
      stack.pop();
    } else if (opening) {
      const attributes = new Map();
      for (const [, name, double, single] of attributeText.matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) attributes.set(name, decode(double ?? single));
      const element = new Element(opening, attributes);
      parent.childNodes.push(element);
      if (!selfClosing) stack.push(element);
    }
  }
  if (position !== source.length || stack.length !== 1 || root.children.length !== 1) throw new Error('Malformed XML');
  return root.children[0];
}

export class DOMParser {
  parseFromString(source) {
    let documentElement = null;
    try { documentElement = parse(source); } catch {}
    return {
      documentElement: documentElement ?? new Element('parsererror', new Map()),
      querySelector: (selector) => selector === 'parsererror' && !documentElement ? {} : null
    };
  }
}
