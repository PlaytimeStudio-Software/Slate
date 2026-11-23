const $ = selector => document.querySelector(selector);
const editor = $('#editor');
const localKey = 'slate-screenplay-v1';
const baseTypes = ['Scene Heading', 'Action', 'Character', 'Dialogue', 'Parenthetical', 'Transition', 'Shot', 'General', 'Outline Action'];
const commands = new Map();
const enterNext = { 'Scene Heading': 'Action', Character: 'Dialogue', Parenthetical: 'Dialogue', Dialogue: 'Action', Transition: 'Scene Heading', General: 'General' };
const tabEmpty = { Action: 'Character', Character: 'Transition', Transition: 'Scene Heading', 'Scene Heading': 'Action', Dialogue: 'Parenthetical', Parenthetical: 'Dialogue' };
const tabAfter = { Character: 'Parenthetical', Dialogue: 'Parenthetical', Parenthetical: 'Dialogue' };
let state = normalize(readLocal(localKey, initial));
let current = 0;
let view = 'script';
let selectedText = '';
const past = [];
const future = [];

function readLocal(key, fallback) {
  try { return JSON.parse(localStorage.getItem(key)) ?? fallback; }
  catch { return fallback; }
}

function normalize(project) {
  const next = project && Array.isArray(project.blocks) ? structuredClone(project) : structuredClone(initial);
  next.title = typeof next.title === 'string' && next.title.trim() ? next.title : 'Untitled Screenplay';
  next.notes = Array.isArray(next.notes) ? next.notes : [];
  next.beats = Array.isArray(next.beats) ? next.beats : [];
  next.blocks = next.blocks.filter(block => Array.isArray(block) && typeof block[0] === 'string' && typeof block[1] === 'string');
  if (!next.blocks.length) next.blocks.push(['Action', '']);
  const ids = new Set();
  for (const block of next.blocks) {
    if (typeof block[3] !== 'string' || !block[3] || ids.has(block[3])) block[3] = uid();
    ids.add(block[3]);
  }
  return next;
}

function uid() {
  return crypto.randomUUID?.() ?? Date.now().toString(36) + '-' + Math.random().toString(36).slice(2);
}

function paragraphTypes() {
  return [...new Set([...baseTypes, ...(state.customElements ?? []).map(element => element.name), ...state.blocks.map(block => block[0])])];
}

function scenes() {
  const result = [];
  state.blocks.forEach(([type, text, , id], index) => {
    if (type !== 'Scene Heading') return;
    if (result.length) result.at(-1).end = index;
    result.push({ index, end: state.blocks.length, title: text.trim().toUpperCase() || 'Untitled Scene', number: result.length + 1, id });
  });
  return result;
}

function toast(message) {
  const notice = $('#toast');
  notice.textContent = message;
  notice.style.display = 'block';
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => notice.style.display = 'none', 3000);
}

function download(name, content, mime = 'text/plain;charset=utf-8') {
  const link = document.createElement('a');
  const url = URL.createObjectURL(content instanceof Blob ? content : new Blob([content], { type: mime }));
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function dialog(title, body) {
  const box = document.createElement('dialog');
  box.className = 'tool-dialog';
  const heading = document.createElement('h2');
  heading.textContent = title;
  heading.id = 'dialog-' + uid();
  box.setAttribute('aria-labelledby', heading.id);
  const close = document.createElement('button');
  close.className = 'dialog-close';
  close.textContent = 'Close';
  close.onclick = () => box.close();
  box.append(heading, body, close);
  box.addEventListener('close', () => box.remove(), { once: true });
  document.body.append(box);
  box.showModal();
  return box;
}

function save({ remote = false } = {}) {
  try {
    localStorage.setItem(localKey, JSON.stringify(state));
    $('#saved').textContent = 'Saved on this device';
  } catch {
    $('#saved').textContent = 'Storage unavailable · export to save';
  }
  updateMeta();
  if (!remote) Slate.onLocalSave?.();
}

function checkpoint() {
  past.push(JSON.stringify(state));
  if (past.length > 80) past.shift();
  future.length = 0;
}

function syncIndex() {
  current = Math.min(current, state.blocks.length - 1);
}

function commit(change) {
  const id = state.blocks[current]?.[3];
  checkpoint();
  change(state);
  state = normalize(state);
  const restored = state.blocks.findIndex(block => block[3] === id);
  if (restored >= 0) current = restored;
  syncIndex();
  render();
  save();
}

function replace(project, { remote = false } = {}) {
  const id = state.blocks[current]?.[3];
  if (remote) {
    past.length = 0;
    future.length = 0;
  } else {
    checkpoint();
  }
  const focused = document.activeElement.closest?.('#editor [data-index]');
  const caret = focused ? selectionOffsets(focused)?.end : null;
  const activeId = focused ? focused.dataset.blockId : id;
  state = normalize(project);
  current = Math.max(0, state.blocks.findIndex(block => block[3] === activeId));
  if (!remote) setView('script');
  render();
  if (focused && remote && editor.children[current]?.dataset.blockId === activeId) focusBlock(current, caret);
  save({ remote });
}

function historyMove(source, target) {
  if (!source.length) return;
  target.push(JSON.stringify(state));
  state = normalize(JSON.parse(source.pop()));
  syncIndex();
  render();
  save();
  if (view === 'script') focusBlock(current);
}

function selectionOffsets(paragraph) {
  const selection = getSelection();
  if (!selection?.rangeCount) return null;
  const range = selection.getRangeAt(0);
  if (!paragraph.contains(range.startContainer) || !paragraph.contains(range.endContainer)) return null;
  const prefix = document.createRange();
  prefix.selectNodeContents(paragraph);
  prefix.setEnd(range.startContainer, range.startOffset);
  const start = prefix.toString().length;
  return { start, end: start + range.toString().length };
}

function textPosition(paragraph, offset) {
  const walker = document.createTreeWalker(paragraph, NodeFilter.SHOW_TEXT);
  let node = walker.nextNode();
  let remaining = offset;
  while (node && remaining > node.length && walker.nextNode()) {
    remaining -= node.length;
    node = walker.currentNode;
  }
  return [node, Math.min(remaining, node.length)];
}

function focusBlock(index, offset = null, highlight = 0) {
  const paragraph = editor.children[index];
  if (!paragraph) return;
  paragraph.focus({ preventScroll: true });
  const range = document.createRange();
  range.selectNodeContents(paragraph);
  range.collapse(false);
  if (offset !== null && paragraph.textContent) {
    range.setStart(...textPosition(paragraph, offset));
    range.setEnd(...textPosition(paragraph, offset + highlight));
  }
  const selection = getSelection();
  selection.removeAllRanges();
  selection.addRange(range);
  if (document.body.classList.contains('typewriter')) paragraph.scrollIntoView({ block: 'center' });
}

function goto(index, offset = null, highlight = 0) {
  if (!state.blocks[index]) return;
  setView('script');
  current = index;
  focusBlock(index, offset, highlight);
  editor.children[index].scrollIntoView({ block: 'center' });
}

function decorate(paragraph, index) {
  const [type, text, emphasis] = state.blocks[index];
  paragraph.className = 'script-block ' + type.toLowerCase().replace(/[^a-z0-9]+/g, '-');
  paragraph.style.fontWeight = emphasis?.bold ? 'bold' : '';
  paragraph.style.fontStyle = emphasis?.italic ? 'italic' : '';
  paragraph.style.textDecoration = emphasis?.underline ? 'underline' : '';
  const custom = state.customElements?.find(element => element.name === type);
  if (custom) {
    paragraph.style.textAlign = custom.align;
    paragraph.style.marginLeft = custom.indent + '%';
    paragraph.style.textTransform = custom.uppercase ? 'uppercase' : '';
  }
  const speaker = characterName(text);
  if (type === 'Character' && /^#[0-9a-f]{6}$/i.test(state.characterColors?.[speaker] ?? '')) {
    paragraph.style.backgroundColor = state.characterColors[speaker] + '33';
  }
  Slate.layoutDecorate?.(paragraph, index);
  Slate.productionDecorate?.(paragraph, index);
  Slate.storyDecorate?.(paragraph, index);
}

function changeType(type) {
  if (state.blocks[current][0] === type) return;
  const offset = selectionOffsets(editor.children[current])?.end;
  checkpoint();
  const block = state.blocks[current];
  const before = block[1];
  block[0] = type;
  if (type === 'Parenthetical' && !before && Slate.typing?.parentheses !== false) block[1] = '()';
  if (type !== 'Parenthetical' && before === '()') block[1] = '';
  Slate.productionOnEdit?.(current, before, block[1]);
  render();
  focusBlock(current, block[1] === '()' ? 1 : offset ?? null);
  save();
}

function insertAfter(index, type) {
  checkpoint();
  const text = type === 'Parenthetical' && Slate.typing?.parentheses !== false ? '()' : '';
  state.blocks.splice(index + 1, 0, [type, text, null, uid()]);
  Slate.productionOnInsert?.(index + 1);
  render();
  focusBlock(index + 1, text ? 1 : 0);
  save();
}

function setText(index, text, caret) {
  const paragraph = editor.children[index];
  const block = state.blocks[index];
  const before = block[1];
  block[1] = text;
  Slate.clearBreaks?.(paragraph);
  paragraph.textContent = text;
  Slate.productionOnEdit?.(index, before, text);
  decorate(paragraph, index);
  if (block[0] === 'Scene Heading') renderScenes();
  focusBlock(index, caret);
  save();
  Slate.paginateSoon?.();
}

function inferType(type, text) {
  if (type === 'Action' && /^(?:INT\.?\s*\/\s*EXT\.|INT\.|EXT\.|I\/E\.|EST\.)\s+\S/i.test(text)) return 'Scene Heading';
  if (type === 'Action' && /^(?:FADE (?:IN|OUT)|CUT TO|DISSOLVE TO|SMASH CUT TO):?$/i.test(text)) return 'Transition';
  return type;
}

function paragraphEdit(paragraph, index, event) {
  const block = state.blocks[index];
  const before = block[1];
  Slate.clearBreaks?.(paragraph);
  block[1] = paragraph.innerText.replace(/\n$/, '');
  Slate.productionOnEdit?.(index, before, block[1]);
  decorate(paragraph, index);
  if (block[0] === 'Scene Heading') renderScenes();
  save();
  Slate.paginateSoon?.();
  Slate.typingInput?.(paragraph, index, event);
}

function handleParagraphKey(event, paragraph, index) {
  if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
  if (Slate.typingKey?.(event, paragraph, index)) return;
  const block = state.blocks[index];
  const blank = !block[1].trim() || (block[0] === 'Parenthetical' && block[1] === '()');
  if (event.key === 'Tab') {
    event.preventDefault();
    const types = paragraphTypes();
    if (event.shiftKey) changeType(types[(types.indexOf(block[0]) - 1 + types.length) % types.length]);
    else if (blank && tabEmpty[block[0]]) changeType(tabEmpty[block[0]]);
    else if (block[0] === 'Scene Heading') {
      if (!block[1].includes(' - ')) {
        checkpoint();
        setText(index, block[1].trimEnd() + ' - ', block[1].trimEnd().length + 3);
        Slate.typingInput?.(paragraph, index);
      }
    } else if (tabAfter[block[0]]) insertAfter(index, tabAfter[block[0]]);
    else if (block[0] === 'Action') changeType('Character');
    else changeType(types[(types.indexOf(block[0]) + 1) % types.length]);
    return;
  }
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault();
    if (blank && Slate.elementPicker) {
      Slate.elementPicker(paragraph);
      return;
    }
    if (block[0] === 'Parenthetical') {
      insertAfter(index, 'Dialogue');
      return;
    }
    checkpoint();
    const offsets = selectionOffsets(paragraph) ?? { start: block[1].length, end: block[1].length };
    const originalText = block[1];
    block[1] = originalText.slice(0, offsets.start);
    block[0] = inferType(block[0], block[1]);
    Slate.productionOnEdit?.(index, originalText, block[1]);
    const nextType = enterNext[block[0]] ?? 'Action';
    state.blocks.splice(index + 1, 0, [nextType, originalText.slice(offsets.end), null, uid()]);
    Slate.productionOnInsert?.(index + 1);
    render();
    focusBlock(index + 1, 0);
    save();
    return;
  }
  const offsets = selectionOffsets(paragraph);
  const deleteEmpty = event.key === 'Backspace' && !block[1] && state.blocks.length > 1;
  const mergePrevious = event.key === 'Backspace' && index > 0 && offsets?.start === 0 && offsets.end === 0;
  if (deleteEmpty || mergePrevious) {
    event.preventDefault();
    checkpoint();
    const previous = state.blocks[index - 1];
    const offset = previous?.[1].length ?? 0;
    Slate.productionOnDelete?.(index, block);
    if (mergePrevious && !deleteEmpty) {
      const before = previous[1];
      previous[1] += block[1];
      Slate.productionOnEdit?.(index - 1, before, previous[1]);
    }
    state.blocks.splice(index, 1);
    current = Math.max(0, index - 1);
    render();
    focusBlock(current, offset);
    save();
  }
}

function renderEditor() {
  const fragment = document.createDocumentFragment();
  state.blocks.forEach(([type, text, , id], index) => {
    const paragraph = document.createElement('p');
    paragraph.contentEditable = 'plaintext-only';
    paragraph.dataset.index = index;
    paragraph.dataset.blockId = id;
    paragraph.textContent = text;
    paragraph.setAttribute('role', 'textbox');
    paragraph.setAttribute('aria-multiline', 'true');
    paragraph.setAttribute('aria-label', type);
    decorate(paragraph, index);
    paragraph.addEventListener('focus', () => {
      current = index;
      syncElement();
      highlightScene();
      if (document.body.classList.contains('typewriter')) paragraph.scrollIntoView({ block: 'center' });
    });
    paragraph.addEventListener('beforeinput', event => {
      checkpoint();
      if (!event.isComposing) Slate.clearBreaks?.(paragraph);
    });
    paragraph.addEventListener('input', event => paragraphEdit(paragraph, index, event));
    paragraph.addEventListener('keydown', event => handleParagraphKey(event, paragraph, index));
    fragment.append(paragraph);
  });
  editor.replaceChildren(fragment);
  Slate.paginateEditor?.();
}

function renderScenes() {
  const list = $('#scenes');
  const sceneList = scenes();
  const filter = $('#search').value.toLowerCase();
  list.replaceChildren();
  for (const scene of sceneList) {
    if (!scene.title.toLowerCase().includes(filter)) continue;
    const button = document.createElement('button');
    button.className = 'scene';
    button.dataset.index = scene.index;
    const number = document.createElement('span');
    number.className = 'scene-num';
    number.textContent = Slate.productionSceneLabel?.(scene.index) || String(scene.number).padStart(2, '0');
    const labels = document.createElement('span');
    const title = document.createElement('strong');
    const sub = document.createElement('small');
    title.textContent = scene.title;
    sub.textContent = (Slate.productionOmitted?.(scene.index) ? 'Omitted scene' : 'Scene ' + scene.number) + (Slate.sceneLength?.(scene) ?? '');
    labels.append(title, sub);
    button.append(number, labels);
    button.onclick = () => goto(scene.index);
    list.append(button);
  }
  if (!list.children.length) {
    const message = document.createElement('p');
    message.className = 'muted';
    message.textContent = filter ? 'No matching scenes.' : 'Scene headings appear here.';
    list.append(message);
  }
  $('#sceneCount').textContent = sceneList.length + (sceneList.length === 1 ? ' scene' : ' scenes');
  highlightScene();
}

function highlightScene() {
  const heading = scenes().filter(scene => scene.index <= current).at(-1);
  document.querySelectorAll('.scene').forEach(button => {
    button.classList.toggle('active', Number(button.dataset.index) === heading?.index);
  });
}

function renderNotes() {
  const container = $('#notes');
  container.replaceChildren();
  state.notes.forEach((text, index) => {
    const note = document.createElement('div');
    note.className = 'note';
    const label = document.createElement('div');
    label.className = 'note-top';
    label.textContent = 'Project note';
    const remove = document.createElement('button');
    remove.textContent = '×';
    remove.setAttribute('aria-label', 'Delete project note');
    remove.onclick = () => commit(project => project.notes.splice(index, 1));
    label.append(remove);
    const field = document.createElement('textarea');
    field.value = typeof text === 'string' ? text : text?.text ?? '';
    field.setAttribute('aria-label', 'Project note ' + (index + 1));
    field.onchange = () => {
      checkpoint();
      state.notes[index] = field.value;
      save();
    };
    note.append(label, field);
    container.append(note);
  });
}

function characterName(value) {
  return value.replace(/\s*\([^)]*\)\s*$/g, '').trim().toUpperCase();
}

function wordCount() {
  return state.blocks.map(block => block[1]).join(' ').trim().split(/\s+/).filter(Boolean).length;
}

function updateMeta() {
  const words = wordCount();
  const sceneCount = scenes().length;
  $('#counts').textContent = words.toLocaleString() + ' words · ' + sceneCount + ' scenes';
  $('#undo').disabled = !past.length;
  $('#redo').disabled = !future.length;
  if (view === 'stats') Slate.renderStatistics?.();
}

function syncElement() {
  const type = state.blocks[current]?.[0] ?? 'Action';
  $('#element').replaceChildren(...paragraphTypes().map(name => new Option(name, name)));
  $('#element').value = type;
  $('#currentElement').textContent = type;
}

function render() {
  Slate.productionPrepare?.();
  $('#title').value = state.title;
  renderEditor();
  renderScenes();
  renderNotes();
  syncElement();
  if (view === 'board') Slate.renderStory?.();
  updateMeta();
}

function setView(next) {
  view = next;
  $('#canvas').hidden = next !== 'script';
  $('#board').hidden = next !== 'board';
  $('#stats').hidden = next !== 'stats';
  document.querySelectorAll('[data-view]').forEach(button => button.classList.toggle('active', button.dataset.view === next));
  if (next === 'board') Slate.renderStory?.();
  updateMeta();
}

window.Slate = {
  get state() { return state; },
  get current() { return current; },
  commit, replace, render, renderScenes, setView, setText, checkpoint, selectionOffsets, setType: changeType, goto, toast, download, dialog, scenes, uid, wordCount, characterName,
  paragraphId: index => state.blocks[index]?.[3],
  getSelectionText: () => selectedText,
  register: (name, callback) => commands.set(name, callback),
  run: name => commands.get(name)?.(),
  types: paragraphTypes
};

document.addEventListener('selectionchange', () => {
  const selection = getSelection();
  if (editor.contains(selection?.anchorNode) && !selection.isCollapsed) selectedText = selection.toString();
  else if (editor.contains(selection?.anchorNode)) selectedText = '';
});

document.querySelectorAll('[data-view]').forEach(button => button.onclick = () => setView(button.dataset.view));
$('#element').onchange = event => changeType(event.target.value);
$('#search').oninput = renderScenes;
$('#title').onchange = event => commit(project => project.title = event.target.value);
$('#addNote').onclick = () => {
  commit(project => project.notes.push(''));
  $('#notes').lastChild.querySelector('textarea').focus();
};
$('#addScene').onclick = () => {
  const index = state.blocks.length;
  commit(project => {
    project.blocks.push(['Scene Heading', 'INT. LOCATION - DAY', null, uid()], ['Action', '', null, uid()]);
    Slate.productionOnInsert?.(index);
    Slate.productionOnInsert?.(index + 1);
  });
  goto(index, 0, state.blocks[index][1].length);
};
$('#focus').onclick = () => {
  const on = document.body.classList.toggle('focus');
  $('#focus').setAttribute('aria-pressed', String(on));
};
$('#zoom').oninput = event => $('#paper').style.zoom = event.target.value;
$('#undo').onclick = () => historyMove(past, future);
$('#redo').onclick = () => historyMove(future, past);
for (const name of ['bold', 'italic', 'underline']) {
  $('#' + name).onmousedown = event => event.preventDefault();
  $('#' + name).onclick = () => {
    checkpoint();
    const block = state.blocks[current];
    block[2] ||= {};
    block[2][name] = !block[2][name];
    decorate(editor.children[current], current);
    save();
  };
}

document.addEventListener('keydown', event => {
  if (!(event.ctrlKey || event.metaKey)) return;
  const key = event.key.toLowerCase();
  const inEditor = editor.contains(event.target);
  if (key === 'z' && (inEditor || !event.target.matches('input, textarea'))) {
    event.preventDefault();
    historyMove(event.shiftKey ? future : past, event.shiftKey ? past : future);
  } else if (key === 's') {
    event.preventDefault();
    save();
    toast('Screenplay saved');
  } else if (key === 'f' && !document.querySelector('dialog[open]')) {
    event.preventDefault();
    Slate.run('find-replace');
  }
});

render();
save({ remote: true });
