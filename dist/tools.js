(() => {
  const S = window.Slate;
  const groups = {
    Project: [
      ['templates', 'New from template'], ['title-page', 'Title page'], ['import', 'Import'],
      ['export', 'Export'], ['print-preview', 'Print and PDF'], ['backups', 'Draft backups']
    ],
    Draft: [
      ['find-replace', 'Find and replace'], ['characters', 'Character manager'], ['alternate-dialogue', 'Alternate dialogue'],
      ['dual-dialogue', 'Dual dialogue'], ['script-note', 'Anchored note'], ['review-spelling', 'Spelling and style'],
      ['custom-elements', 'Custom elements'], ['insert-symbol', 'Insert symbol'], ['read-aloud', 'Read aloud']
    ],
    Plan: [
      ['beat-board', 'Beat board'], ['outline', 'Outline editor'], ['structure', 'Story structure'],
      ['beat-flow', 'Beat connections'], ['boneyard', 'Archived beats'], ['reorder-scenes', 'Reorder scenes']
    ],
    Production: [
      ['revisions', 'Revision sets'], ['track-changes', 'Track changes'], ['scene-numbers', 'Scene numbers'],
      ['lock-scenes', 'Lock scene numbers'], ['lock-pages', 'Lock pages'], ['omit-scene', 'Omit or restore scene'],
      ['tag-selection', 'Production tags'], ['breakdown', 'Production breakdown'], ['reports', 'Reports and breakdowns']
    ],
    Workspace: [
      ['workspace', 'Appearance and writing modes'], ['sprint', 'Sprint timer'], ['collaboration', 'Live collaboration']
    ]
  };

  function node(tag, text, className) {
    const element = document.createElement(tag);
    if (text) element.textContent = text;
    if (className) element.className = className;
    return element;
  }

  function button(label, run, style) {
    const element = node('button', label, style);
    element.type = 'button';
    element.onclick = run;
    return element;
  }

  function input(label, type = 'text', value = '') {
    const field = node('input');
    field.type = type;
    field.value = value;
    field.setAttribute('aria-label', label);
    return field;
  }

  function labeled(label, control) {
    const labelNode = node('label', label, 'tool-field');
    labelNode.append(control);
    return labelNode;
  }

  function select(values, current) {
    const field = node('select');
    values.forEach(value => field.add(new Option(value, value)));
    field.value = current ?? values[0];
    return field;
  }

  function openCommands(defaultFilter = '') {
    const body = node('div');
    const filter = input('Search tools', 'search', defaultFilter);
    filter.placeholder = 'Search tools';
    const items = node('div', '', 'tool-grid');
    body.append(filter, items);
    const box = S.dialog('Screenwriting tools', body);
    function draw() {
      items.replaceChildren();
      const search = filter.value.toLowerCase().trim();
      for (const [name, group] of Object.entries(groups)) {
        const matches = group.filter(([, title]) => (name + ' ' + title).toLowerCase().includes(search));
        if (!matches.length) continue;
        const section = node('section', '', 'tool-group');
        section.append(node('h3', name));
        for (const [id, title] of matches) section.append(button(title, () => { box.close(); S.run(id); }));
        items.append(section);
      }
      if (!items.children.length) items.append(node('p', 'No tools match your search.'));
    }
    filter.oninput = draw;
    draw();
    filter.focus();
  }

  $('#tools').onclick = () => openCommands();
  document.querySelectorAll('[data-command]').forEach(control => control.onclick = () => S.run(control.dataset.command));
  document.addEventListener('keydown', event => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      if (!document.querySelector('dialog[open]')) openCommands();
    }
  });

  S.register('find-replace', () => {
    const body = node('div');
    const query = input('Find');
    const replacement = input('Replace with');
    const caseSensitive = input('Match case', 'checkbox');
    const matchList = node('div', '', 'tool-results');
    function matches() {
      const term = caseSensitive.checked ? query.value : query.value.toLowerCase();
      if (!term) return [];
      return S.state.blocks.flatMap(([type, text], index) => {
        const haystack = caseSensitive.checked ? text : text.toLowerCase();
        const positions = [];
        for (let from = 0; from < haystack.length;) {
          const position = haystack.indexOf(term, from);
          if (position < 0) break;
          positions.push({ index, position, text, type });
          from = position + term.length;
        }
        return positions;
      });
    }
    let box;
    const redraw = () => {
      const results = matches();
      matchList.replaceChildren(node('p', results.length + ' matches', 'muted'));
      for (const { index, position, text, type } of results.slice(0, 100)) {
        const label = text.length > 100 ? '…' + text.slice(Math.max(0, position - 30), position + 60) + '…' : text;
        matchList.append(button(type + ' · ' + label, () => {
          box.close();
          S.goto(index, position, query.value.length);
        }));
      }
    };
    query.oninput = redraw;
    caseSensitive.onchange = redraw;
    body.append(labeled('Find', query), labeled('Replace with', replacement), labeled('Match case', caseSensitive),
      button('Replace all', () => {
        const results = matches();
        if (!results.length) return;
        S.commit(project => {
          for (const { index, position } of results.reverse()) {
            const block = project.blocks[index];
            const before = block[1];
            block[1] = before.slice(0, position) + replacement.value + before.slice(position + query.value.length);
            S.productionOnEdit?.(index, before, block[1]);
          }
        });
        redraw();
        S.toast('Replaced ' + results.length + ' matches');
      }, 'primary'), matchList);
    query.value = S.getSelectionText();
    box = S.dialog('Find and replace', body);
    redraw();
    query.focus();
  });

  S.register('characters', () => {
    const body = node('div');
    const rows = node('div', '', 'tool-results');
    const cast = new Map();
    S.state.blocks.forEach(([type, text], index) => {
      if (type !== 'Character') return;
      const speaker = S.characterName(text);
      if (speaker && !cast.has(speaker)) cast.set(speaker, index);
    });
    const box = S.dialog('Characters', body);
    if (!cast.size) rows.append(node('p', 'Add a Character element to your script to build the cast list.'));
    for (const [name, index] of [...cast].sort()) {
      const field = input('New name for ' + name, 'text', name);
      const swatch = input('Highlight color for ' + name, 'color', S.state.characterColors?.[name] ?? '#87ae9c');
      const row = node('div', '', 'tool-row');
      swatch.onchange = () => S.commit(project => {
        project.characterColors ||= {};
        project.characterColors[name] = swatch.value;
      });
      row.append(field, swatch, button('Rename', () => {
        const nextName = field.value.trim().toUpperCase();
        if (!nextName || nextName === name) return;
        const expression = new RegExp('(?<![\\p{L}\\p{N}])' + [...name].map(ch => /[a-z0-9 ]/i.test(ch) ? ch : '\\u{' + ch.codePointAt(0).toString(16) + '}').join('') + '(?![\\p{L}\\p{N}])', 'giu');
        const rewrite = text => typeof text === 'string' ? text.replace(expression, () => nextName) : text;
        S.commit(project => {
          project.blocks.forEach((block, i) => {
            const before = block[1];
            block[1] = rewrite(before);
            if (before !== block[1]) S.productionOnEdit?.(i, before, block[1]);
          });
          for (const beat of project.beats) {
            beat.title = rewrite(beat.title);
            beat.text = rewrite(beat.text);
          }
          if (project.characterColors?.[name]) {
            project.characterColors[nextName] = project.characterColors[name];
            delete project.characterColors[name];
          }
        });
        box.close();
        S.run('characters');
      }), button('Jump', () => { box.close(); S.goto(index); }));
      rows.append(row);
    }
    body.append(rows);
  });

  S.register('custom-elements', () => {
    const body = node('div');
    const name = input('Element name');
    name.maxLength = 35;
    const alignment = select(['left', 'center', 'right']);
    const indent = input('Left indent percent', 'number', '0');
    indent.min = 0;
    indent.max = 65;
    const uppercase = input('Uppercase', 'checkbox');
    const existing = (S.state.customElements ?? []).map(item => item.name).join(', ');
    const box = S.dialog('Custom elements', body);
    if (existing) body.append(node('p', existing));
    body.append(labeled('Element name', name), labeled('Alignment', alignment), labeled('Left indent (%)', indent),
      labeled('Uppercase', uppercase), button('Create element', () => {
        const value = name.value.trim();
        if (!value || S.types().some(type => type.toLowerCase() === value.toLowerCase())) {
          S.toast('Enter a unique element name');
          return;
        }
        S.commit(project => {
          project.customElements ||= [];
          project.customElements.push({ name: value, align: alignment.value, indent: Math.min(65, Math.max(0, Number(indent.value))), uppercase: uppercase.checked });
        });
        box.close();
        S.toast(value + ' is available in the element menu');
      }, 'primary'));
  });

  S.register('dual-dialogue', () => {
    const block = S.state.blocks[S.current];
    let index = S.current;
    while (index > 0 && ['Dialogue', 'Parenthetical'].includes(S.state.blocks[index][0])) index--;
    if (!['Character', 'Dialogue', 'Parenthetical'].includes(block[0]) || S.state.blocks[index][0] !== 'Character' ||
        S.state.blocks[index - 1]?.[0] !== 'Dialogue') {
      S.toast('Select the second cue in two adjacent speeches');
      return;
    }
    S.commit(project => {
      project.blocks[index][4] ||= {};
      project.blocks[index][4].dual = !project.blocks[index][4].dual;
    });
    S.goto(index);
  });

  S.register('insert-symbol', () => {
    const body = node('div', '', 'symbol-grid');
    const box = S.dialog('Insert a symbol', body);
    for (const symbol of ['—', '–', '…', '©', '™', '°', '•', '→', '★', '♪', '✓', '🎬', '💡', '❤️', '🔥']) {
      body.append(button(symbol, () => {
        const index = S.current;
        S.commit(project => {
          const before = project.blocks[index][1];
          project.blocks[index][1] += symbol;
          S.productionOnEdit?.(index, before, project.blocks[index][1]);
        });
        box.close();
        S.goto(index);
      }));
    }
  });

  S.register('review-spelling', () => {
    const body = node('div');
    body.append(node('p', 'Spelling suggestions are available from your browser in the screenplay editor.'));
    const list = node('div', '', 'tool-results');
    const box = S.dialog('Spelling and style', body);
    const problems = [
      [/\b(\p{L}+)\s+\1\b/giu, 'Repeated word'],
      [/\S {2,}\S/g, 'Extra spaces'],
      [/\b[A-Za-z]{2,}\s+[,.!?]/g, 'Space before punctuation'],
      [/\b(?:could|should|would) of\b/gi, 'Check “have” versus “of”']
    ];
    S.state.blocks.forEach(([type, text], index) => {
      problems.forEach(([pattern, label]) => {
        for (const match of text.matchAll(pattern)) list.append(button(label + ' · ' + match[0], () => {
          box.close();
          S.goto(index, match.index, match[0].length);
        }));
      });
    });
    if (!list.children.length) list.append(node('p', 'No repeated words, extra spaces, or common usage issues found.'));
    body.append(list);
  });

  S.register('read-aloud', () => {
    if (!('speechSynthesis' in window)) {
      S.toast('Speech playback is unavailable in this browser');
      return;
    }
    const body = node('div');
    const voice = select(['System default', ...speechSynthesis.getVoices().map(entry => entry.name)]);
    const scope = select(['Current scene', 'Full screenplay', 'Dialogue only']);
    body.append(labeled('Voice', voice), labeled('Read', scope), button('Play', () => {
      const scene = S.scenes().filter(item => item.index <= S.current).at(-1);
      let blocks = S.state.blocks;
      if (scope.value === 'Current scene' && scene) blocks = blocks.slice(scene.index, scene.end);
      if (scope.value === 'Dialogue only') blocks = blocks.filter(block => ['Character', 'Dialogue'].includes(block[0]));
      speechSynthesis.cancel();
      for (const [type, text] of blocks) {
        if (!text.trim()) continue;
        const line = new SpeechSynthesisUtterance(text);
        line.voice = speechSynthesis.getVoices().find(entry => entry.name === voice.value) ?? null;
        line.rate = type === 'Dialogue' ? 0.95 : 1;
        speechSynthesis.speak(line);
      }
    }, 'primary'), button('Stop', () => speechSynthesis.cancel()));
    const box = S.dialog('Read aloud', body);
    box.addEventListener('close', () => speechSynthesis.cancel());
  });

  function stored(key, fallback) {
    try { return JSON.parse(localStorage.getItem(key)) ?? fallback; }
    catch { return fallback; }
  }

  function remember(key, value) {
    try { localStorage.setItem(key, JSON.stringify(value)); }
    catch { S.toast('Browser storage is full or unavailable'); }
  }

  const settings = stored('slate-preferences', { theme: 'Light', typewriter: false, compact: false });
  function applySettings() {
    document.body.dataset.theme = settings.theme.toLowerCase();
    document.body.classList.toggle('typewriter', settings.typewriter);
    document.body.classList.toggle('compact-script', settings.compact);
    remember('slate-preferences', settings);
  }
  applySettings();
  S.register('workspace', () => {
    const body = node('div');
    const theme = select(['Light', 'Midnight'], settings.theme);
    const movement = input('Center the current paragraph', 'checkbox');
    movement.checked = settings.typewriter;
    const compact = input('Compact script spacing', 'checkbox');
    compact.checked = settings.compact;
    const update = () => {
      Object.assign(settings, { theme: theme.value, typewriter: movement.checked, compact: compact.checked });
      applySettings();
    };
    [theme, movement, compact].forEach(control => control.onchange = update);
    body.append(labeled('Appearance', theme), labeled('Typewriter mode', movement), labeled('Compact editing view', compact));
    S.dialog('Workspace settings', body);
  });

  S.register('backups', () => {
    const key = 'slate-draft-backups';
    const body = node('div');
    const list = node('div', '', 'tool-results');
    const label = input('Backup name');
    label.placeholder = 'Optional backup name';
    const box = S.dialog('Draft backups', body);
    const items = stored(key, []);
    const show = () => {
      list.replaceChildren();
      for (const [index, item] of items.entries()) {
        const row = node('div', '', 'tool-row');
        row.append(node('span', item.label + ' · ' + new Date(item.time).toLocaleString()),
          button('Restore', () => { S.replace(item.data); box.close(); S.toast('Backup restored · Undo to return to your previous draft'); }),
          button('Download', () => S.download(item.label + '.json', JSON.stringify(item.data, null, 2), 'application/json')),
          button('Delete', () => { items.splice(index, 1); remember(key, items); show(); }));
        list.append(row);
      }
      if (!items.length) list.append(node('p', 'No backups saved on this device.'));
    };
    body.append(label, button('Save backup', () => {
      items.unshift({ label: label.value.trim() || S.state.title, time: Date.now(), data: structuredClone(S.state) });
      remember(key, items.slice(0, 15));
      if (items.length > 15) items.length = 15;
      show();
    }, 'primary'), list);
    show();
  });

  let sprint = null;
  const activity = stored('slate-writing-activity', []);
  function sprintLabel() {
    if (!sprint) return '';
    const remaining = Math.max(0, Math.ceil((sprint.end - Date.now()) / 1000));
    return Math.floor(remaining / 60) + ':' + String(remaining % 60).padStart(2, '0');
  }
  function finishSprint() {
    if (!sprint) return;
    const words = S.wordCount() - sprint.startWords;
    activity.unshift({ time: Date.now(), words, seconds: Math.round((Date.now() - sprint.start) / 1000) });
    remember('slate-writing-activity', activity.slice(0, 100));
    clearInterval(sprint.interval);
    sprint = null;
    $('#sprintStatus').hidden = true;
    S.toast('Sprint complete · ' + (words >= 0 ? '+' : '') + words + ' words');
    S.renderStatistics();
  }
  S.register('sprint', () => {
    const body = node('div');
    const duration = input('Minutes', 'number', '15');
    duration.min = 1;
    duration.max = 180;
    const box = S.dialog('Writing sprint', body);
    if (sprint) body.append(node('p', sprintLabel() + ' remaining'), button('Finish sprint', () => {
      finishSprint();
      box.close();
    }));
    else body.append(labeled('Minutes', duration), button('Start sprint', () => {
      const minutes = Number(duration.value);
      if (!Number.isInteger(minutes) || minutes < 1 || minutes > 180) return S.toast('Enter 1–180 minutes');
      const start = Date.now();
      sprint = { start, end: start + minutes * 60000, startWords: S.wordCount() };
      const update = () => {
        if (Date.now() >= sprint.end) return finishSprint();
        $('#sprintStatus').hidden = false;
        $('#sprintStatus').textContent = 'Sprint ' + sprintLabel();
      };
      sprint.interval = setInterval(update, 1000);
      update();
      box.close();
    }, 'primary'));
  });

  S.renderStatistics = () => {
    const panel = $('#stats');
    if (panel.hidden) return;
    const words = S.wordCount();
    const characters = new Set(S.state.blocks.filter(block => block[0] === 'Character').map(block => S.characterName(block[1])).filter(Boolean));
    const metrics = node('div', '', 'statistics-metrics');
    const values = [[words, 'Words'], [S.scenes().length, 'Scenes'], [characters.size, 'Characters'], [S.state.blocks.length, 'Paragraphs']];
    for (const [value, label] of values) {
      const card = node('div', '', 'metric');
      card.append(node('strong', value.toLocaleString()), node('span', label));
      metrics.append(card);
    }
    const log = node('div', '', 'tool-results');
    for (const entry of activity.slice(0, 12)) log.append(node('p', new Date(entry.time).toLocaleString() +
      ' · ' + Math.floor(entry.seconds / 60) + ' min · ' + (entry.words >= 0 ? '+' : '') + entry.words + ' words'));
    if (!log.children.length) log.append(node('p', 'Your completed writing sprints will appear here.', 'muted'));
    panel.replaceChildren(node('h1', 'Writing statistics'), metrics, node('h2', 'Writing sprints'),
      button('Sprint timer', () => S.run('sprint'), 'primary'), log);
  };
})();
