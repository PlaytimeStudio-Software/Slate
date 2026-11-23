(() => {
  const S = window.Slate;
  const editor = document.querySelector('#editor');
  const shortcutTypes = ['Scene Heading', 'Action', 'Character', 'Parenthetical', 'Dialogue', 'Transition', 'Shot', 'General', 'Outline Action'];
  const intros = ['INT. ', 'EXT. ', 'INT./EXT. ', 'I/E. '];
  const introPattern = /^(?:INT\.?\s*\/\s*EXT\.?|EXT\.?\s*\/\s*INT\.?|I\/E\.?|INT\.?|EXT\.?|EST\.?)\s+/i;
  const times = ['DAY', 'NIGHT', 'MORNING', 'EVENING', 'DAWN', 'DUSK', 'LATER', 'CONTINUOUS', 'MOMENTS LATER', 'SAME'];
  const transitions = ['CUT TO:', 'FADE IN:', 'FADE OUT.', 'FADE TO BLACK.', 'DISSOLVE TO:', 'SMASH CUT TO:', 'MATCH CUT TO:', 'INTERCUT WITH:'];
  const extensions = ['V.O.', 'O.S.', 'O.C.', "CONT'D"];
  const options = { contd: true, parentheses: true, quotes: false, dashes: false };
  try { Object.assign(options, JSON.parse(localStorage.getItem('slate-typing'))); }
  catch {}
  S.typing = options;

  const popup = document.createElement('div');
  popup.className = 'suggest';
  popup.setAttribute('role', 'listbox');
  popup.hidden = true;
  document.body.append(popup);
  let open = null;

  function close() {
    open = null;
    popup.hidden = true;
  }

  function show(next) {
    open = next;
    popup.replaceChildren(...next.items.map((item, position) => {
      const row = document.createElement('div');
      row.setAttribute('role', 'option');
      row.setAttribute('aria-selected', String(position === next.selected));
      row.append(item);
      if (next.picker && shortcutTypes.includes(item)) {
        const key = document.createElement('kbd');
        key.textContent = 'Ctrl ' + (shortcutTypes.indexOf(item) + 1);
        row.append(key);
      }
      row.onmousedown = event => event.preventDefault();
      row.onclick = () => {
        open.selected = position;
        accept();
      };
      return row;
    }));
    const selection = getSelection();
    const caret = selection.rangeCount ? selection.getRangeAt(0).getBoundingClientRect() : null;
    const anchor = caret?.height ? caret : next.paragraph.getBoundingClientRect();
    popup.hidden = false;
    popup.style.left = Math.max(8, Math.min(anchor.left, innerWidth - popup.offsetWidth - 8)) + 'px';
    popup.style.top = (anchor.bottom + popup.offsetHeight + 6 > innerHeight ? anchor.top - popup.offsetHeight - 4 : anchor.bottom + 4) + 'px';
    popup.children[next.selected]?.scrollIntoView({ block: 'nearest' });
  }

  function move(step) {
    open.selected = (open.selected + step + open.items.length) % open.items.length;
    show(open);
  }

  function speakers(index) {
    const names = [];
    const { blocks } = S.state;
    for (let offset = 1; offset < blocks.length; offset += 1) {
      for (const position of [index - offset, index + offset]) {
        const name = blocks[position]?.[0] === 'Character' ? S.characterName(blocks[position][1]) : '';
        if (name && !names.includes(name)) names.push(name);
      }
    }
    // In a two-person exchange the next speaker is usually the one before last.
    if (names.length > 1) names.splice(0, 2, names[1], names[0]);
    return names;
  }

  function headingParts(kind) {
    const values = [];
    for (const [type, text] of S.state.blocks) {
      if (type !== 'Scene Heading') continue;
      const [place] = text.replace(introPattern, '').toUpperCase().split(' - ');
      const value = kind === 'location' ? place.trim() : '';
      if (value && !values.includes(value)) values.push(value);
    }
    return values;
  }

  function candidates(index, caret) {
    const [type, text] = S.state.blocks[index];
    if (caret !== text.length && !(type === 'Character' && text.slice(caret) === ')')) return null;
    const upper = text.toUpperCase();
    const starting = (list, prefix, minimum = 1) => prefix.length < minimum ? [] : list.filter(item => item.startsWith(prefix) && item !== prefix);
    if (type === 'Character') {
      const bracket = upper.lastIndexOf('(');
      if (bracket >= 0) {
        const prefix = upper.slice(bracket + 1, caret);
        return { items: starting(extensions, prefix, 0), from: bracket + 1, suffix: ')', complete: true };
      }
      return { items: starting(speakers(index), upper), from: 0, suffix: '', complete: true };
    }
    if (type === 'Transition') {
      const used = S.state.blocks.filter(block => block[0] === 'Transition').map(block => block[1].toUpperCase().trim());
      return { items: starting([...new Set([...transitions, ...used])], upper), from: 0, suffix: '', complete: true };
    }
    if (type !== 'Scene Heading') return null;
    const dash = upper.lastIndexOf(' - ');
    if (dash >= 0) return { items: starting(times, upper.slice(dash + 3), 0), from: dash + 3, suffix: '', complete: true };
    const intro = upper.match(introPattern)?.[0];
    if (intro) return { items: starting(headingParts('location'), upper.slice(intro.length)), from: intro.length, suffix: '', complete: false };
    return { items: starting(intros, upper), from: 0, suffix: '', complete: false };
  }

  function suggest(paragraph, index) {
    const caret = S.selectionOffsets(paragraph)?.end;
    const found = caret === undefined ? null : candidates(index, caret);
    if (!found?.items.length) close();
    else show({ ...found, paragraph, index, selected: 0 });
  }

  function accept() {
    const { picker, items, selected, index, from, suffix } = open;
    const item = items[selected];
    close();
    if (picker) {
      S.setType(item);
      return;
    }
    const text = S.state.blocks[index][1].slice(0, from) + item + suffix;
    S.setText(index, text, text.length);
  }

  function smartText(paragraph, index, event) {
    if (event?.inputType !== 'insertText' || !event.data) return false;
    const caret = S.selectionOffsets(paragraph)?.end;
    const text = S.state.blocks[index][1];
    if (caret === undefined || text.slice(caret - event.data.length, caret) !== event.data) return false;
    const before = text.slice(0, caret - 1);
    let replacement;
    let start = caret - 1;
    if (options.quotes && event.data === '"') replacement = /(^|[\s(\[{—-])$/.test(before) ? '“' : '”';
    else if (options.quotes && event.data === "'") replacement = /(^|[\s(\[{—-])$/.test(before) ? '‘' : '’';
    else if (options.dashes && event.data === '-' && before.endsWith('-')) {
      replacement = '—';
      start = caret - 2;
    }
    if (!replacement) return false;
    S.setText(index, text.slice(0, start) + replacement + text.slice(caret), start + replacement.length);
    return true;
  }

  S.typingInput = (paragraph, index, event) => {
    if (event?.isComposing) return;
    smartText(paragraph, index, event);
    suggest(editor.children[index], index);
  };

  S.typingKey = (event, paragraph) => {
    if (!open) return false;
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      move(event.key === 'ArrowDown' ? 1 : -1);
      return true;
    }
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
      return true;
    }
    if (event.key === 'Tab' || event.key === 'Enter') {
      event.preventDefault();
      // Enter on a finished cue, time of day or transition also moves on to the next paragraph.
      const moveOn = event.key === 'Enter' && !open.picker && open.complete;
      accept();
      if (moveOn) editor.children[S.current].dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      return true;
    }
    if (open.picker) {
      const match = event.key.length === 1 ? open.items.find(item => item[0].toLowerCase() === event.key.toLowerCase()) : null;
      if (match) {
        event.preventDefault();
        open.selected = open.items.indexOf(match);
        accept();
        return true;
      }
      close();
    }
    return false;
  };

  S.elementPicker = paragraph => {
    const items = S.types();
    show({ picker: true, items, paragraph, index: S.current, selected: Math.max(0, items.indexOf(S.state.blocks[S.current][0])) });
  };

  editor.addEventListener('focusout', close);
  document.querySelector('#canvas').addEventListener('scroll', close);

  document.addEventListener('keydown', event => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || !editor.contains(event.target)) return;
    const type = shortcutTypes[Number(event.key) - 1];
    if (!type) return;
    event.preventDefault();
    close();
    S.setType(type);
  });

  S.register('typing-options', () => {
    const body = document.createElement('div');
    for (const [key, label] of [
      ['contd', "Add (CONT'D) when a character speaks again in the same scene"],
      ['parentheses', 'Add brackets to a new parenthetical'],
      ['quotes', 'Turn straight quotes into curly quotes'],
      ['dashes', 'Turn two hyphens into a dash']
    ]) {
      const row = document.createElement('label');
      row.className = 'tool-field';
      const box = document.createElement('input');
      box.type = 'checkbox';
      box.checked = options[key];
      box.onchange = () => {
        options[key] = box.checked;
        try { localStorage.setItem('slate-typing', JSON.stringify(options)); }
        catch {}
        S.paginateEditor();
      };
      row.append(label, box);
      body.append(row);
    }
    S.dialog('Typing', body);
  });
})();
