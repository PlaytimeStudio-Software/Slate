(() => {
  'use strict';
  const Slate = window.Slate;
  const palette = {
    Blue: '#2d5b9d',
    Pink: '#a2476e',
    Yellow: '#8a6b08',
    Green: '#34765a',
    Goldenrod: '#a35808',
    Buff: '#795845',
    Salmon: '#c24437',
    Cherry: '#9c2e48',
  };
  const categories = ['Cast', 'Extras', 'Props', 'Wardrobe', 'Set dressing', 'Makeup', 'Vehicles', 'Animals', 'Stunts', 'Practical effects', 'Visual effects', 'Sound', 'Locations', 'Other'];
  const id = () => Slate.uid?.() ?? globalThis.crypto.randomUUID();
  const now = () => new Date().toISOString();

  function production(state = Slate.state) {
    return state.production ??= {
      numbering: false,
      lockedScenes: null,
      lockedPages: null,
      omitted: [],
      tags: [],
      notes: [],
      alternatives: {},
      tracking: false,
      showMarks: true,
      currentSet: '',
      sets: [],
      marks: {},
      snapshots: [],
    };
  }
  Slate.ensureProduction = production;

  function element(tag, value, className) {
    const result = document.createElement(tag);
    if (value !== undefined) result.textContent = value;
    if (className) result.className = className;
    return result;
  }

  function button(label, handler, className = 'production-button') {
    const result = element('button', label, className);
    result.type = 'button';
    result.addEventListener('click', handler);
    return result;
  }

  function actionRow(...items) {
    const row = element('div', undefined, 'production-actions');
    row.append(...items);
    return row;
  }

  function field(title, control) {
    const label = element('label', undefined, 'production-field');
    label.append(element('span', title), control);
    return label;
  }

  function select(options, selected) {
    const input = document.createElement('select');
    for (const value of options) {
      const [key, label] = Array.isArray(value) ? value : [value, value];
      const option = element('option', label);
      option.value = key;
      input.append(option);
    }
    if (selected !== undefined) input.value = selected;
    return input;
  }

  function dialog(title, content) {
    content.classList.add('production-panel');
    const result = Slate.dialog(title, content);
    result.classList.add('production-dialog');
    return result;
  }

  function sceneAt(index) {
    return Slate.scenes().findLast((scene) => scene.index <= index);
  }

  function blockIndex(blockId) {
    return Slate.state.blocks.findIndex((block) => block[3] === blockId);
  }

  function snapshotBlocks() {
    Slate.state.blocks.forEach((_, index) => Slate.paragraphId(index));
    return structuredClone(Slate.state.blocks);
  }

  function capture(state, name, blocks) {
    const data = production(state);
    data.snapshots.push({id: id(), name, date: now(), title: state.title, blocks});
    if (data.snapshots.length > 30) data.snapshots.shift();
  }

  // Locked numbers stay with scene headings. Insertions take a suffix from the
  // preceding lock, including 0A before the first locked scene.
  function sceneNumbers() {
    const data = production();
    const scenes = Slate.scenes();
    const result = new Map();
    let last = '0';
    let nextSuffix = 0;
    const locks = data.lockedScenes;
    const reserved = new Set(locks ? Object.values(locks) : []);
    for (const scene of scenes) {
      if (!locks) {
        const imported = Slate.state.blocks[scene.index]?.[4]?.sceneNumber;
        result.set(scene.id, imported == null || imported === '' ? String(scene.number) : String(imported));
        continue;
      }
      const value = Object.hasOwn(locks, scene.id) ? locks[scene.id] : undefined;
      if (value !== undefined) {
        last = value;
        nextSuffix = 0;
        result.set(scene.id, last);
        continue;
      }
      let nextNumber;
      do {
        let suffix = '';
        for (let n = ++nextSuffix; n > 0; n = Math.floor((n - 1) / 26)) {
          suffix = String.fromCharCode(65 + (n - 1) % 26) + suffix;
        }
        nextNumber = last + suffix;
      } while (reserved.has(nextNumber));
      result.set(scene.id, nextNumber);
      reserved.add(nextNumber);
    }
    return result;
  }

  function toggleSceneNumbers() {
    Slate.commit((state) => {
      const data = production(state);
      data.numbering = !data.numbering;
      Slate.toast(data.numbering ? 'Scene numbers shown' : 'Scene numbers hidden');
    });
  }

  function toggleSceneLocks() {
    const numbers = sceneNumbers();
    Slate.commit((state) => {
      const data = production(state);
      data.lockedScenes = data.lockedScenes ? null : Object.fromEntries(numbers);
      if (data.lockedScenes) data.numbering = true;
      Slate.toast(data.lockedScenes ? 'Scene numbers locked' : 'Scene number locks removed');
    });
  }

  function togglePageLocks() {
    const current = production();
    const anchors = current.lockedPages ? null : Slate.pageAnchors?.();
    if (!current.lockedPages && (!anchors || !Object.keys(anchors).length)) {
      return Slate.toast('Open a paginated script before locking pages');
    }
    Slate.commit((state) => { production(state).lockedPages = anchors; });
    Slate.toast(anchors ? 'Current page starts locked' : 'Page locks removed');
  }

  function toggleOmit() {
    const scene = sceneAt(Slate.current);
    if (!scene) return Slate.toast('Select a scene first');
    Slate.commit((state) => {
      const data = production(state);
      if (data.omitted.includes(scene.id)) {
        data.omitted = data.omitted.filter((sceneId) => sceneId !== scene.id);
        Slate.toast('Scene restored');
      } else {
        data.omitted.push(scene.id);
        Slate.toast('Scene omitted from production output');
      }
    });
  }

  function beginTracking() {
    const data = production();
    const blocks = !data.tracking && !data.snapshots.length ? snapshotBlocks() : null;
    Slate.commit((state) => {
      const current = production(state);
      if (!current.currentSet && !current.tracking) {
        const first = {id: id(), name: 'Blue revision', color: 'Blue', date: now()};
        current.sets.push(first);
        current.currentSet = first.id;
      }
      if (blocks) capture(state, 'Before revisions', blocks);
      current.tracking = !current.tracking;
      Slate.toast(current.tracking ? 'Revision tracking on' : 'Revision tracking off');
    });
  }

  function revised(index, before, after, kind = 'edit') {
    const data = production();
    if (!data.tracking || (kind === 'edit' && before === after)) return;
    const blockId = Slate.paragraphId(index);
    if (!blockId) return;
    const previous = data.marks[blockId];
    if (previous?.pending) {
      previous.set = data.currentSet;
      previous.after = after;
      if (kind === 'delete') {
        if (previous.kind === 'insert') delete data.marks[blockId];
        else {
          previous.kind = kind;
          previous.block = structuredClone(Slate.state.blocks[index]);
          previous.index = index;
          previous.left = Slate.state.blocks[index - 1]?.[3];
          previous.right = Slate.state.blocks[index + 1]?.[3];
        }
      }
      if (previous.kind === 'edit' && previous.before === after) delete data.marks[blockId];
      return;
    }
    data.marks[blockId] = {
      set: data.currentSet,
      before,
      after,
      index,
      type: Slate.state.blocks[index]?.[0] ?? 'Action',
      block: kind === 'delete' ? structuredClone(Slate.state.blocks[index]) : undefined,
      left: kind === 'delete' ? Slate.state.blocks[index - 1]?.[3] : undefined,
      right: kind === 'delete' ? Slate.state.blocks[index + 1]?.[3] : undefined,
      kind,
      pending: true,
      priorSet: previous?.set,
    };
  }

  function acceptChange(state, blockId, reject) {
    const data = production(state);
    const mark = data.marks[blockId];
    if (!mark?.pending) return;
    if (!reject) {
      mark.pending = false;
      return;
    }
    const index = state.blocks.findIndex((block) => block[3] === blockId);
    if (mark.kind === 'delete' && index < 0) {
      const block = mark.block ?? [mark.type, mark.before, null, blockId];
      block[1] = mark.before;
      const left = mark.left ? state.blocks.findIndex((item) => item[3] === mark.left) : -1;
      const right = mark.right ? state.blocks.findIndex((item) => item[3] === mark.right) : -1;
      const insertion = right >= 0 ? right : left >= 0 ? left + 1 : Math.min(mark.index, state.blocks.length);
      state.blocks.splice(insertion, 0, block);
    } else if (mark.kind === 'insert' && index >= 0 && state.blocks.length > 1) {
      state.blocks.splice(index, 1);
    } else if (index >= 0) {
      state.blocks[index][1] = mark.before;
    }
    if (mark.priorSet) {
      data.marks[blockId] = {...mark, set: mark.priorSet, pending: false};
    } else delete data.marks[blockId];
  }

  function changeTable(headers, records) {
    const wrap = element('div', undefined, 'production-table-wrap');
    const table = document.createElement('table');
    const head = table.createTHead().insertRow();
    for (const value of headers) {
      const cell = element('th', value);
      cell.scope = 'col';
      head.append(cell);
    }
    const body = table.createTBody();
    for (const record of records) {
      const row = body.insertRow();
      for (const value of record) {
        const cell = row.insertCell();
        if (value instanceof Element) cell.append(value);
        else cell.textContent = value ?? '';
      }
    }
    wrap.append(table);
    return wrap;
  }

  function compare(snapshot, wrapper) {
    const prior = new Map(snapshot.blocks.map((block) => [block[3], block]));
    const current = new Map(snapshotBlocks().map((block) => [block[3], block]));
    const rows = [];
    if (Slate.state.title !== snapshot.title) rows.push(['Title', snapshot.title, Slate.state.title]);
    const oldOrder = [...prior.keys()].filter((blockId) => current.has(blockId));
    const newOrder = [...current.keys()].filter((blockId) => prior.has(blockId));
    if (JSON.stringify(oldOrder) !== JSON.stringify(newOrder)) rows.push(['Paragraph order', 'Saved order', 'Current order']);
    for (const blockId of new Set([...prior.keys(), ...current.keys()])) {
      const old = prior.get(blockId);
      const active = current.get(blockId);
      if (JSON.stringify(old) === JSON.stringify(active)) continue;
      const label = !old ? 'Added' : !active ? 'Removed' : old[0] !== active[0] ? 'Element' : old[1] === active[1] ? 'Formatting' : 'Edited';
      rows.push([label, old ? old[0] + ' · ' + old[1] : '', active ? active[0] + ' · ' + active[1] : '']);
    }
    wrapper.replaceChildren(element('h3', 'Compare with ' + snapshot.name));
    wrapper.append(rows.length ? changeTable(['Change', 'Saved version', 'Current script'], rows) : element('p', 'The screenplay matches this version.'));
  }

  function revisions() {
    const data = production();
    const content = element('div');
    const body = element('div');
    content.append(body);
    function refresh() {
      const current = production();
      const status = element('p', current.tracking ? 'Edits are tracked in the selected revision set.' : 'Turn on tracking to mark new edits and review changes.', 'production-hint');
      const tracking = button(current.tracking ? 'Stop tracking' : 'Track changes', () => {
        beginTracking();
        refresh();
      });
      const marks = button(current.showMarks ? 'Hide revision marks' : 'Show revision marks', () => {
        Slate.commit((state) => { production(state).showMarks = !current.showMarks; });
        refresh();
      });
      const clearMarks = button('Clear accepted marks', () => {
        Slate.commit((state) => {
          const data = production(state);
          data.marks = Object.fromEntries(Object.entries(data.marks).filter(([, mark]) => mark.pending));
        });
        refresh();
      });
      clearMarks.disabled = !Object.values(current.marks).some((mark) => !mark.pending);
      const setOptions = current.sets.map((set) => [set.id, set.name]);
      if (!setOptions.length) setOptions.push(['', 'No revision sets']);
      const active = select(setOptions, current.currentSet);
      active.onchange = () => {
        Slate.commit((state) => { production(state).currentSet = active.value; });
        refresh();
      };
      const color = select(Object.keys(palette));
      const setName = element('input');
      setName.placeholder = 'e.g. Network notes';
      const addSet = button('Add set', () => {
        const set = {id: id(), name: setName.value.trim() || color.value + ' revision', color: color.value, date: now()};
        Slate.commit((state) => {
          const next = production(state);
          next.sets.push(set);
          next.currentSet = set.id;
        });
        refresh();
      });
      const pending = Object.entries(current.marks).filter(([, mark]) => mark.pending);
      const changeSection = element('section', undefined, 'production-section');
      changeSection.append(element('h3', 'Pending changes (' + pending.length + ')'));
      if (pending.length) {
        changeSection.append(actionRow(
          button('Accept all changes', () => {
            Slate.commit((state) => {
              for (const [blockId] of pending) acceptChange(state, blockId, false);
            });
            refresh();
          }),
          button('Reject all changes', () => {
            Slate.commit((state) => {
              for (const [blockId] of [...pending].reverse()) acceptChange(state, blockId, true);
            });
            refresh();
          }),
        ));
        changeSection.append(changeTable(['Element', 'Before', 'After', 'Review'], pending.map(([blockId, mark]) => {
          const review = actionRow(...[false, true].map((reject) => button(reject ? 'Reject' : 'Accept', () => {
            Slate.commit((state) => acceptChange(state, blockId, reject));
            refresh();
          })));
          return [mark.type, mark.kind === 'insert' ? '—' : mark.before, mark.kind === 'delete' ? '—' : mark.after, review];
        })));
      } else changeSection.append(element('p', 'No changes waiting for review.', 'production-hint'));
      const versions = element('section', undefined, 'production-section');
      const name = element('input');
      name.placeholder = 'e.g. First draft';
      const versionTable = element('div');
      const saveVersion = button('Save version', () => {
        const blocks = snapshotBlocks();
        Slate.commit((state) => capture(state, name.value.trim() || 'Draft ' + (current.snapshots.length + 1), blocks));
        refresh();
      });
      versions.append(element('h3', 'Version history'), actionRow(field('Version name', name), saveVersion));
      if (current.snapshots.length) {
        versions.append(changeTable(['Version', 'Saved', 'Actions'], [...current.snapshots].reverse().map((version) => [
          version.name,
          new Date(version.date).toLocaleString(),
          actionRow(button('Compare', () => compare(version, versionTable)), button('Restore', () => {
            const confirmRow = actionRow(element('span', 'Restore “' + version.name + '”?'), button('Restore this version', () => {
              const backup = snapshotBlocks();
              Slate.commit((state) => {
                capture(state, 'Before restoring ' + version.name, backup);
                state.title = version.title;
                state.blocks = structuredClone(version.blocks);
                production(state).marks = {};
              });
              refresh();
            }), button('Cancel', () => versionTable.replaceChildren()));
            versionTable.replaceChildren(confirmRow);
          })),
        ])));
      }
      versions.append(versionTable);
      body.replaceChildren(status, actionRow(tracking, marks, clearMarks), actionRow(field('Active revision set', active), field('Set name', setName), field('Color', color), addSet), changeSection, versions);
    }
    if (!data.sets.length && !data.snapshots.length) content.dataset.empty = 'true';
    refresh();
    dialog('Revisions and versions', content);
  }

  function tagSelection() {
    const scene = sceneAt(Slate.current);
    if (!scene) return Slate.toast('Select a scene first');
    const rawSelection = Slate.getSelectionText?.() || window.getSelection()?.toString() || '';
    const value = element('input');
    value.value = rawSelection.trim().slice(0, 150);
    value.maxLength = 150;
    const category = select(categories, 'Props');
    const scope = select([['paragraph', 'Current paragraph'], ['scene', 'Whole scene']], rawSelection ? 'paragraph' : 'scene');
    const content = element('div');
    const listing = element('div');
    const error = element('p', '', 'production-hint');
    const defaultId = Slate.paragraphId(Slate.current);
    const updateList = () => {
      const rows = production().tags.filter((tag) => tag.sceneId === scene.id).map((tag) => [
        tag.category, tag.name, tag.blockId ? 'Paragraph' : 'Scene',
        button('Remove', () => {
          Slate.commit((state) => {
            const next = production(state);
            next.tags = next.tags.filter(({id: tagId}) => tag.id !== tagId);
          });
          updateList();
        }),
      ]);
      listing.replaceChildren(rows.length ? changeTable(['Category', 'Item', 'Scope', ''], rows) : element('p', 'This scene has no production tags.', 'production-hint'));
    };
    const addTag = button('Add tag', () => {
      if (!value.value.trim()) {
        error.textContent = 'Enter the item you want to tag.';
        value.focus();
        return;
      }
      const tag = {id: id(), name: value.value.trim(), category: category.value, sceneId: scene.id, blockId: scope.value === 'scene' ? null : defaultId};
      if (production().tags.some((item) => item.name === tag.name && item.category === tag.category && item.sceneId === tag.sceneId && item.blockId === tag.blockId)) {
        error.textContent = 'This item is already tagged here.';
        return;
      }
      Slate.commit((state) => { production(state).tags.push(tag); });
      value.value = '';
      error.textContent = '';
      updateList();
    });
    content.append(element('p', scene.title, 'production-hint'), actionRow(field('Item', value), field('Category', category), field('Apply to', scope), addTag), error, listing);
    updateList();
    dialog('Production tags', content);
  }

  function scriptNote() {
    const paragraphId = Slate.paragraphId(Slate.current);
    if (!paragraphId) return Slate.toast('Select a paragraph first');
    const content = element('div');
    const list = element('div');
    const input = element('textarea');
    input.rows = 3;
    input.placeholder = 'Write a note for this paragraph';
    const refresh = () => {
      const threads = production().notes.filter((note) => note.blockId === paragraphId);
      list.replaceChildren();
      for (const note of threads) {
        const card = element('article', undefined, 'production-note');
        card.append(element('p', note.text), element('small', new Date(note.date).toLocaleString() + (note.resolved ? ' · Resolved' : '')));
        for (const reply of note.replies) card.append(element('p', reply.text, 'production-reply'));
        const reply = element('input');
        reply.placeholder = 'Add a reply';
        card.append(actionRow(field('Reply', reply), button('Post', () => {
          if (!reply.value.trim()) return;
          Slate.commit((state) => { production(state).notes.find((item) => item.id === note.id).replies.push({text: reply.value.trim(), date: now()}); });
          refresh();
        }), button(note.resolved ? 'Reopen' : 'Resolve', () => {
          Slate.commit((state) => { production(state).notes.find((item) => item.id === note.id).resolved = !note.resolved; });
          refresh();
        })));
        list.append(card);
      }
      if (!threads.length) list.append(element('p', 'This paragraph has no notes.', 'production-hint'));
    };
    content.append(list, field('New note', input), button('Add note', () => {
      if (!input.value.trim()) return input.focus();
      Slate.commit((state) => { production(state).notes.push({id: id(), blockId: paragraphId, text: input.value.trim(), date: now(), resolved: false, replies: []}); });
      input.value = '';
      refresh();
    }));
    refresh();
    dialog('Paragraph notes', content);
  }

  function alternateDialogue() {
    const index = Slate.current;
    if (Slate.state.blocks[index]?.[0] !== 'Dialogue') return Slate.toast('Select a dialogue paragraph first');
    const paragraphId = Slate.paragraphId(index);
    const content = element('div');
    const list = element('div');
    const input = element('textarea');
    input.rows = 3;
    const refresh = () => {
      const active = Slate.state.blocks[blockIndex(paragraphId)];
      const alternatives = production().alternatives[paragraphId] ?? [];
      list.replaceChildren(element('p', active?.[1] || '(Empty dialogue)', 'production-dialogue-original'));
      if (!alternatives.length) list.append(element('p', 'There are no alternate lines yet.', 'production-hint'));
      alternatives.forEach((alternate, position) => {
        const line = element('textarea');
        line.value = alternate;
        line.setAttribute('aria-label', 'Alternate line ' + (position + 1));
        const row = actionRow(line, button('Save edit', () => {
          if (!line.value.trim()) return line.focus();
          Slate.commit((state) => { production(state).alternatives[paragraphId][position] = line.value.trim(); });
          refresh();
        }), button('Use line', () => {
          if (!line.value.trim()) return line.focus();
          const currentIndex = blockIndex(paragraphId);
          Slate.commit((state) => {
            const p = state.blocks[currentIndex];
            revised(currentIndex, p[1], line.value.trim());
            production(state).alternatives[paragraphId][position] = p[1];
            p[1] = line.value.trim();
          });
          refresh();
        }), button('Remove', () => {
          Slate.commit((state) => { production(state).alternatives[paragraphId].splice(position, 1); });
          refresh();
        }));
        list.append(row);
      });
    };
    content.append(list, field('New alternate line', input), button('Add alternate', () => {
      if (!input.value.trim()) return input.focus();
      Slate.commit((state) => { (production(state).alternatives[paragraphId] ??= []).push(input.value.trim()); });
      input.value = '';
      refresh();
    }));
    refresh();
    dialog('Alternate dialogue', content);
  }

  const wordCount = (text) => text.trim().split(/\s+/).filter(Boolean).length;

  function reportData(kind) {
    const data = production();
    const blocks = Slate.state.blocks;
    const scenes = Slate.scenes();
    const numbering = sceneNumbers();
    const sceneName = (scene) => scene ? numbering.get(scene.id) + ' · ' + scene.title : '—';
    const pageNumbers = Slate.pageNumbers?.();
    const page = (index) => pageNumbers ? pageNumbers[index] ?? '—' : Slate.pageOf?.(index) ?? '—';
    const ext = /^(INT\.\/EXT\.|EXT\.\/INT\.|INT\/EXT\.|I\/E\.|INT\.|EXT\.|EST\.)\s*/i;
    const sceneRows = scenes.map((scene, index) => {
      const end = scenes[index + 1]?.index ?? blocks.length;
      const [place, ...time] = scene.title.replace(ext, '').split(/\s+[-–—]\s+/);
      return {scene, end, location: place, time: time.join(' - '), setting: scene.title.match(ext)?.[1] ?? '', omitted: data.omitted.includes(scene.id)};
    });
    if (kind === 'scenes') return {
      headers: ['Scene', 'Heading', 'Interior/Exterior', 'Location', 'Time', 'Page', 'Paragraphs', 'Status'],
      rows: sceneRows.map(({scene, end, location, time, setting, omitted}) => [numbering.get(scene.id), scene.title, setting, location, time, page(scene.index), end - scene.index, omitted ? 'Omitted' : 'Active']),
    };
    if (kind === 'locations') {
      const grouped = new Map();
      for (const row of sceneRows.filter((item) => !item.omitted)) {
        const key = row.location.toUpperCase();
        if (!grouped.has(key)) grouped.set(key, []);
        grouped.get(key).push(numbering.get(row.scene.id));
      }
      return {headers: ['Location', 'Appearances', 'Scene numbers'], rows: [...grouped].sort().map(([name, numbers]) => [name, numbers.length, numbers.join(', ')])};
    }
    const activeScenes = new Set(sceneRows.filter((row) => !row.omitted).map(({scene}) => scene.id));
    const cast = new Map();
    const dialogue = [];
    const script = [];
    let speaker = '';
    let currentScene;
    let sceneIndex = 0;
    blocks.forEach(([type, text], index) => {
      if (scenes[sceneIndex]?.index === index) {
        currentScene = scenes[sceneIndex++];
        speaker = '';
      }
      if (currentScene && !activeScenes.has(currentScene.id)) return;
      script.push([page(index), sceneName(currentScene), type, text]);
      if (type === 'Character') {
        speaker = text.trim().replace(/(?:\s*\([^)]*\)\s*)+$/, '').toUpperCase();
        if (speaker && !cast.has(speaker)) cast.set(speaker, {scenes: new Set(), cues: 0, words: 0});
        if (speaker) {
          const record = cast.get(speaker);
          if (currentScene) record.scenes.add(numbering.get(currentScene.id));
          record.cues++;
        }
      } else if ((type === 'Dialogue' || type === 'Parenthetical') && speaker) {
        const words = type === 'Dialogue' ? wordCount(text) : 0;
        cast.get(speaker).words += words;
        dialogue.push([speaker, sceneName(currentScene), page(index), type, text, words]);
      } else speaker = '';
    });
    if (kind === 'cast') return {headers: ['Character', 'Scenes', 'Scene numbers', 'Cues', 'Spoken words'], rows: [...cast].sort().map(([name, record]) => [name, record.scenes.size, [...record.scenes].join(', '), record.cues, record.words])};
    if (kind === 'dialogue') return {headers: ['Character', 'Scene', 'Page', 'Element', 'Text', 'Words'], rows: dialogue};
    if (kind === 'script') return {headers: ['Page', 'Scene', 'Element', 'Text'], rows: script};
    if (kind === 'notes') return {
      headers: ['Page', 'Scene', 'Note', 'Status', 'Replies'],
      rows: [
        ...Slate.state.notes.map((text) => ['—', 'Project', typeof text === 'string' ? text : text.text, '', '']),
        ...data.notes.map((note) => {
          const index = blockIndex(note.blockId);
          return [index >= 0 ? page(index) : '—', sceneName(sceneAt(index)), note.text, note.resolved ? 'Resolved' : 'Open', note.replies.map((reply) => reply.text).join('\n')];
        }),
      ],
    };
    if (kind === 'tags' || kind === 'breakdown') {
      const rows = data.tags.map((tag) => {
        const scene = scenes.find((item) => item.id === tag.sceneId);
        const index = tag.blockId ? blockIndex(tag.blockId) : scene?.index;
        return [sceneName(scene), tag.category, tag.name, index >= 0 ? page(index) : '—'];
      });
      rows.sort((a, b) => {
        const primary = kind === 'tags' ? 1 : 0;
        return a[primary].localeCompare(b[primary], undefined, {numeric: true}) || a[2].localeCompare(b[2]);
      });
      return {headers: ['Scene', 'Category', 'Item', 'Page'], rows};
    }
    const byType = new Map();
    for (const [, , type, text] of script) {
      const count = byType.get(type) ?? [0, 0];
      count[0]++;
      count[1] += wordCount(text);
      byType.set(type, count);
    }
    return {headers: ['Element', 'Paragraphs', 'Words', '% of paragraphs'], rows: [...byType].map(([type, [paragraphs, words]]) => [type, paragraphs, words, (paragraphs / script.length * 100).toFixed(1)])};
  }

  function csv(rows) {
    return '\uFEFF' + rows.map((row) => row.map((value) => {
      if (typeof value === 'number') return String(value);
      const text = String(value ?? '');
      const safe = /^\s*[=+\-@\t\r]/.test(text) ? "'" + text : text;
      return '"' + safe.replaceAll('"', '""') + '"';
    }).join(',')).join('\r\n');
  }

  function reports(defaultKind = 'scenes') {
    const content = element('div');
    const kind = select([
      ['scenes', 'Scene report'], ['locations', 'Location report'], ['cast', 'Cast report'], ['dialogue', 'Character dialogue'], ['script', 'Script elements'], ['notes', 'Script notes'], ['tags', 'Tags by category'], ['breakdown', 'Breakdown by scene'], ['statistics', 'Element statistics'],
    ], defaultKind);
    const search = element('input');
    search.placeholder = 'Filter rows';
    const view = element('div');
    let shown;
    const refresh = () => {
      const report = reportData(kind.value);
      const filter = search.value.toLowerCase().trim();
      shown = {headers: report.headers, rows: report.rows.filter((row) => row.some((value) => String(value).toLowerCase().includes(filter)))};
      view.replaceChildren(shown.rows.length ? changeTable(shown.headers, shown.rows) : element('p', 'No matching entries.', 'production-hint'));
      const summary = element('p', shown.rows.length + ' ' + (shown.rows.length === 1 ? 'entry' : 'entries'), 'production-hint');
      view.prepend(summary);
    };
    const exportButton = button('Export CSV', () => {
      Slate.download((Slate.state.title || 'Screenplay') + ' - ' + kind.value + '.csv', csv([shown.headers, ...shown.rows]), 'text/csv;charset=utf-8');
    });
    kind.onchange = refresh;
    search.oninput = refresh;
    content.append(actionRow(field('Report', kind), field('Filter', search), exportButton), view);
    refresh();
    dialog('Production reports', content);
  }

  let currentLayout;
  Slate.productionPrepare = () => {
    const state = Slate.state;
    const data = production();
    const numbers = data.numbering ? sceneNumbers() : new Map();
    const labels = new Map();
    const omitted = new Set();
    const notes = new Map();
    const tags = new Map();
    const increment = (map, key) => map.set(key, (map.get(key) ?? 0) + 1);
    const scenes = Slate.scenes();
    const headings = new Map(scenes.map((scene) => [scene.id, scene]));
    for (const scene of scenes) {
      if (numbers.has(scene.id)) labels.set(scene.index, numbers.get(scene.id));
      if (data.omitted.includes(scene.id)) {
        for (let index = scene.index; index < scene.end; index++) omitted.add(index);
      }
    }
    for (const note of data.notes) {
      if (!note.resolved) increment(notes, note.blockId);
    }
    for (const tag of data.tags) {
      const marker = tag.blockId || headings.get(tag.sceneId)?.id;
      if (marker) increment(tags, marker);
    }
    currentLayout = {state, length: state.blocks.length, labels, omitted, notes, tags};
  };

  function layout() {
    const state = Slate.state;
    if (!currentLayout || currentLayout.state !== state || currentLayout.length !== state.blocks.length) Slate.productionPrepare();
    return currentLayout;
  }

  Slate.productionSceneLabel = (index) => layout().labels.get(index) ?? '';
  Slate.productionSceneLocked = () => Boolean(production().lockedScenes);
  Slate.productionPageLocks = () => production().lockedPages ?? null;

  Slate.productionRevisionColor = (index) => {
    const data = production();
    const revisionId = data.marks[Slate.state.blocks[index]?.[3]]?.set;
    const color = data.showMarks && data.sets.find((set) => set.id === revisionId)?.color;
    return color ? palette[color] ?? '' : '';
  };

  Slate.productionOmitted = (index) => layout().omitted.has(index);
  Slate.productionPrintText = (index) => {
    const paragraph = Slate.state.blocks[index];
    if (!Slate.productionOmitted(index)) return paragraph?.[1];
    return paragraph?.[0] === 'Scene Heading' ? 'OMITTED' : null;
  };
  Slate.productionOnEdit = (index, before, after) => revised(index, before, after);
  Slate.productionOnDelete = (index, block) => revised(index, block?.[1] ?? '', '', 'delete');
  Slate.productionOnInsert = (index) => revised(index, '', Slate.state.blocks[index]?.[1] ?? '', 'insert');
  Slate.productionDecorate = (paragraph, index) => {
    const data = production();
    const blockId = Slate.state.blocks[index]?.[3];
    const color = Slate.productionRevisionColor(index);
    const rendered = layout();
    const omitted = rendered.omitted.has(index);
    paragraph.classList.toggle('production-omitted', omitted);
    paragraph.dataset.sceneNumber = Slate.productionSceneLabel(index);
    paragraph.dataset.revision = color ? '*' : '';
    paragraph.style.setProperty('--revision-color', color || 'transparent');
    const notes = rendered.notes.get(blockId);
    const tags = rendered.tags.get(blockId);
    const alternate = data.alternatives[blockId]?.length ?? 0;
    paragraph.classList.toggle('production-annotated', Boolean(notes || tags || alternate));
    paragraph.title = [notes && notes + ' open note(s)', tags && tags + ' tag(s)', alternate && alternate + ' alternate line(s)', omitted && 'Omitted from production output'].filter(Boolean).join(' · ');
  };

  Slate.register('revisions', revisions);
  Slate.register('track-changes', beginTracking);
  Slate.register('scene-numbers', toggleSceneNumbers);
  Slate.register('lock-scenes', toggleSceneLocks);
  Slate.register('lock-pages', togglePageLocks);
  Slate.register('omit-scene', toggleOmit);
  Slate.register('tag-selection', tagSelection);
  Slate.register('reports', () => reports());
  Slate.register('breakdown', () => reports('breakdown'));
  Slate.register('script-note', scriptNote);
  Slate.register('alternate-dialogue', alternateDialogue);
})();
