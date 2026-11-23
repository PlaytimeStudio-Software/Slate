(() => {
  const icons = {
    new: 'M6 3h8l4 4v14H6zM14 3v4h4M12 11v6M9 14h6',
    import: 'M3 7h6l2 2h10v10H3z',
    export: 'M12 3v12M8 11l4 4 4-4M4 19h16',
    print: 'M7 8V3h10v5M5 8h14v9H5zM8 14h8v7H8z',
    backups: 'M12 3a9 9 0 1 0 .01 0M12 7v5l3 2',
    undo: 'M8 5L3 10l5 5M3 10h11a5.5 5.5 0 0 1 0 11h-3',
    redo: 'M16 5l5 5-5 5M21 10H10a5.5 5.5 0 0 0 0 11h3',
    find: 'M10.5 4a6.5 6.5 0 1 0 .01 0M15.5 15.5L21 21',
    characters: 'M9 5a3.5 3.5 0 1 0 .01 0M2.5 21c0-4 3-6 6.5-6s6.5 2 6.5 6M17 6a3 3 0 1 1 0 6M18 15c2.5.5 4 2.5 4 6',
    script: 'M5 6h14M5 10h14M8 14h8M8 18h8',
    board: 'M3 4h8v7H3zM13 4h8v7h-8zM3 13h8v7H3zM13 13h8v7h-8z',
    stats: 'M4 20V10M10 20V4M16 20v-8M22 20H2',
    outline: 'M4 6h3M10 6h10M7 12h3M13 12h7M10 18h3M16 18h4',
    structure: 'M4 5h6v5H4zM14 14h6v5h-6zM10 7.5h4v9',
    flow: 'M6 4a2.5 2.5 0 1 0 .01 0M18 15a2.5 2.5 0 1 0 .01 0M8 8l8 8',
    archive: 'M3 5h18v4H3zM5 9v10h14V9M10 13h4',
    reorder: 'M8 4v16M4 8l4-4 4 4M16 20V4M12 16l4 4 4-4',
    note: 'M4 4h16v12l-5 5H4zM15 21v-5h5',
    symbol: 'M5 19h5v-2a6 6 0 1 1 4 0v2h5',
    dual: 'M3 6h7M3 10h7M3 14h5M14 6h7M14 10h7M14 14h5',
    alternate: 'M4 5h16v10H9l-5 4z',
    elements: 'M4 6h16M4 12h10M4 18h8M18 15v6M15 18h6',
    title: 'M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M10 15h4',
    spelling: 'M4 15l4-10 4 10M5.5 12h5M14 16l3 3 5-7',
    speak: 'M4 9h4l5-4v14l-5-4H4zM16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11',
    sprint: 'M12 8a6.5 6.5 0 1 0 .01 0M12 11v4M9 3h6',
    appearance: 'M12 3a9 9 0 1 0 .01 0M12 3v18',
    tools: 'M5 5h14v14H5zM9 9l3 3-3 3M13 15h3',
    revisions: 'M12 3l9 5-9 5-9-5zM3 13l9 5 9-5',
    track: 'M4 20l4-1L19 8l-3-3L5 16zM14 7l3 3',
    numbers: 'M9 3L7 21M17 3l-2 18M4 9h17M3 15h17',
    lock: 'M6 11h12v9H6zM8.5 11V7.5a3.5 3.5 0 0 1 7 0V11',
    lockPage: 'M6 3h8l4 4v14H6zM10 13h4v4h-4zM11 13v-1.5a1 1 0 0 1 2 0V13',
    omit: 'M12 3a9 9 0 1 0 .01 0M5.6 5.6l12.8 12.8',
    tag: 'M3 12V4h8l10 10-8 8zM7.5 7a1 1 0 1 0 .01 0',
    breakdown: 'M3 5h18v14H3zM3 10h18M9 5v14',
    reports: 'M6 3h12v18H6zM9 8h6M9 12h6M9 16h3',
    focus: 'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5',
    navigator: 'M3 5h18v14H3zM9 5v14',
    notes: 'M3 5h18v14H3zM15 5v14',
    scene: 'M3 5h18v14H3zM12 9v6M9 12h6',
    shortcuts: 'M3 7h18v10H3zM7 11h1M11 11h1M15 11h1M8 14h8',
    welcome: 'M4 11l8-7 8 7v9h-5v-6H9v6H4z',
    about: 'M12 3a9 9 0 1 0 .01 0M12 11v6M12 7.5v.5',
    dark: 'M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z',
    logo: 'M9 7h10l-4 10H5z'
  };

  const tabs = [
    ['Home', [
      ['File', [['New', 'new', { command: 'templates' }], ['Open', 'import', { command: 'import' }], ['Export', 'export', { command: 'export' }]]],
      ['Font', [{ styles: true }]],
      ['Script elements', [{ element: true }, ['Dual dialogue', 'dual', { command: 'dual-dialogue' }]]],
      ['Insert', [['Scene', 'scene', { command: 'add-scene' }], ['Note', 'note', { command: 'script-note' }]]],
      ['Proofing', [['Spelling', 'spelling', { command: 'review-spelling' }], ['Find', 'find', { command: 'find-replace' }]]],
      ['Views', [['Script', 'script', { view: 'script' }], ['Beat board', 'board', { view: 'board' }], ['Outline', 'outline', { command: 'outline' }], ['Navigator', 'navigator', { command: 'toggle-navigator' }]]]
    ]],
    ['File', [
      ['Script', [['New', 'new', { command: 'templates' }], ['Open', 'import', { id: 'import' }], ['Export', 'export', { id: 'export' }], ['Print and PDF', 'print', { id: 'print' }]]],
      ['Setup', [['Title page', 'title', { command: 'title-page' }], ['Backups', 'backups', { command: 'backups' }]]]
    ]],
    ['Edit', [
      ['Search', [['Find and replace', 'find', { command: 'find-replace' }]]],
      ['Script', [['Characters', 'characters', { command: 'characters' }], ['Reorder scenes', 'reorder', { command: 'reorder-scenes' }]]]
    ]],
    ['View', [
      ['Views', [['Script', 'script', { view: 'script' }], ['Beat board', 'board', { view: 'board' }], ['Statistics', 'stats', { view: 'stats' }], ['Outline', 'outline', { command: 'outline' }]]],
      ['Panels', [['Navigator', 'navigator', { command: 'toggle-navigator' }], ['Notes', 'notes', { command: 'toggle-notes' }]]],
      ['Window', [['Focus mode', 'focus', { id: 'focus', pressed: false }], ['Dark mode', 'dark', { command: 'toggle-theme', pressed: false }], ['Appearance', 'appearance', { command: 'workspace' }]]]
    ]],
    ['Format', [
      ['Elements', [['Custom elements', 'elements', { command: 'custom-elements' }]]],
      ['Dialogue', [['Dual dialogue', 'dual', { command: 'dual-dialogue' }], ['Alternate dialogue', 'alternate', { command: 'alternate-dialogue' }]]]
    ]],
    ['Insert', [
      ['Script', [['Scene', 'scene', { command: 'add-scene' }], ['Symbol', 'symbol', { command: 'insert-symbol' }]]],
      ['Notes', [['Paragraph note', 'note', { command: 'script-note' }], ['Project note', 'notes', { command: 'add-note' }]]]
    ]],
    ['Document', [
      ['Story', [['Beat board', 'board', { command: 'beat-board' }], ['Outline', 'outline', { command: 'outline' }], ['Structure', 'structure', { command: 'structure' }], ['Connections', 'flow', { command: 'beat-flow' }], ['Archived beats', 'archive', { command: 'boneyard' }]]],
      ['Script', [['Title page', 'title', { command: 'title-page' }], ['Characters', 'characters', { command: 'characters' }], ['Statistics', 'stats', { view: 'stats' }]]]
    ]],
    ['Tools', [
      ['Writing', [['Spelling', 'spelling', { command: 'review-spelling' }], ['Read aloud', 'speak', { command: 'read-aloud' }], ['Sprint timer', 'sprint', { command: 'sprint' }], ['Typing', 'shortcuts', { command: 'typing-options' }]]],
      ['Search', [['All tools', 'tools', { id: 'tools' }]]]
    ]],
    ['Production', [
      ['Revisions', [['Revision sets', 'revisions', { command: 'revisions' }], ['Track changes', 'track', { command: 'track-changes' }]]],
      ['Numbering', [['Scene numbers', 'numbers', { command: 'scene-numbers' }], ['Lock scenes', 'lock', { command: 'lock-scenes' }], ['Lock pages', 'lockPage', { command: 'lock-pages' }], ['Omit scene', 'omit', { command: 'omit-scene' }]]],
      ['Breakdown', [['Tags', 'tag', { command: 'tag-selection' }], ['Breakdown', 'breakdown', { command: 'breakdown' }], ['Reports', 'reports', { command: 'reports' }]]]
    ]],
    ['Help', [
      ['Slate', [['Welcome', 'welcome', { command: 'welcome' }], ['Shortcuts', 'shortcuts', { command: 'shortcuts' }], ['About', 'about', { command: 'about' }]]]
    ]]
  ];

  function node(tag, text, className) {
    const element = document.createElement(tag);
    if (text) element.textContent = text;
    if (className) element.className = className;
    return element;
  }

  function icon(name) {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', icons[name]);
    svg.append(path);
    return svg;
  }

  function ribbonButton([label, glyph, { command, view, id, pressed }]) {
    const button = node('button', '', 'ribbon-button');
    button.type = 'button';
    button.append(icon(glyph), node('span', label));
    if (command) button.dataset.command = command;
    if (view) button.dataset.view = view;
    if (id) button.id = id;
    if (pressed !== undefined) button.setAttribute('aria-pressed', String(pressed));
    // Keeps the caret and selection in the script while a ribbon command runs.
    button.onmousedown = event => event.preventDefault();
    return button;
  }

  function styleButtons() {
    const row = node('div', '', 'ribbon-styles');
    for (const [id, label] of [['bold', 'B'], ['italic', 'I'], ['underline', 'U']]) {
      const button = node('button', label);
      button.type = 'button';
      button.id = id;
      button.title = id[0].toUpperCase() + id.slice(1);
      row.append(button);
    }
    return row;
  }

  function elementSelect() {
    const select = node('select');
    select.id = 'element';
    select.setAttribute('aria-label', 'Paragraph type');
    return select;
  }

  const ribbon = document.querySelector('#ribbon');
  const tabList = node('div', '', 'ribbon-tabs');
  tabList.setAttribute('role', 'tablist');
  const panels = [];
  tabs.forEach(([name, groups], index) => {
    const tab = node('button', name);
    tab.type = 'button';
    tab.setAttribute('role', 'tab');
    tab.id = 'ribbon-tab-' + index;
    const panel = node('div', '', 'ribbon-panel');
    panel.setAttribute('role', 'tabpanel');
    panel.setAttribute('aria-labelledby', tab.id);
    for (const [title, items] of groups) {
      const group = node('div', '', 'ribbon-group');
      const controls = node('div', '', 'ribbon-controls');
      for (const item of items) controls.append(item.styles ? styleButtons() : item.element ? elementSelect() : ribbonButton(item));
      group.append(controls, node('span', title, 'ribbon-group-title'));
      panel.append(group);
    }
    tab.onclick = () => {
      panels.forEach(([otherTab, otherPanel]) => {
        otherTab.setAttribute('aria-selected', String(otherTab === tab));
        otherPanel.hidden = otherPanel !== panel;
      });
    };
    panels.push([tab, panel]);
    tabList.append(tab);
  });
  ribbon.append(tabList, ...panels.map(([, panel]) => panel));
  panels[0][0].click();

  document.querySelector('.app-logo').append(icon('logo'));
  document.querySelector('#undo').append(icon('undo'));
  document.querySelector('#redo').append(icon('redo'));
  document.querySelector('.quick-theme').append(icon('dark'));

  function stored(key, fallback) {
    try { return JSON.parse(localStorage.getItem(key)) ?? fallback; }
    catch { return fallback; }
  }

  function remember(key, value) {
    try { localStorage.setItem(key, JSON.stringify(value)); }
    catch {}
  }

  document.addEventListener('DOMContentLoaded', () => {
    const S = window.Slate;
    const panelState = stored('slate-panels', { navigator: true, notes: true });
    const launch = stored('slate-welcome', { show: true });

    function applyPanels() {
      document.body.classList.toggle('hide-navigator', !panelState.navigator);
      document.body.classList.toggle('hide-notes', !panelState.notes);
      for (const [name, key] of [['toggle-navigator', 'navigator'], ['toggle-notes', 'notes']]) {
        document.querySelectorAll('[data-command="' + name + '"]').forEach(button => button.setAttribute('aria-pressed', String(panelState[key])));
      }
      remember('slate-panels', panelState);
    }

    function togglePanel(key) {
      panelState[key] = !panelState[key];
      applyPanels();
    }

    function updateStatus() {
      const scene = S.scenes().filter(item => item.index <= S.current).at(-1);
      document.querySelector('#statusScene').textContent = scene ? 'Scene ' + scene.number + ' · ' + scene.title : 'No scene';
      const { pages, pageByBlock } = S.pagination();
      document.querySelector('#statusPage').textContent = 'Page ' + (pageByBlock[S.current] ?? '1') + ' of ' + pages.length;
    }

    function shortcuts() {
      const body = node('div', '', 'shortcut-list');
      for (const [keys, action] of [
        ['Tab', 'Move to the element that usually comes next, or accept a suggestion'],
        ['Shift + Tab', 'Step back through the elements'],
        ['Enter', 'Start the next paragraph; on an empty line, choose an element'],
        ['Ctrl or Cmd + 1 to 9', 'Scene Heading, Action, Character, Parenthetical, Dialogue, Transition, Shot, General, Outline Action'],
        ['Shift + Enter', 'Break the line inside a paragraph'],
        ['Ctrl or Cmd + Z', 'Undo'],
        ['Ctrl or Cmd + Shift + Z', 'Redo'],
        ['Ctrl or Cmd + S', 'Save'],
        ['Ctrl or Cmd + F', 'Find and replace'],
        ['Ctrl or Cmd + K', 'Search all tools']
      ]) body.append(node('kbd', keys), node('span', action));
      S.dialog('Keyboard shortcuts', body);
    }

    function about() {
      const body = node('div');
      body.append(
        node('p', 'Slate is Playtime Studio\'s screenwriting application for writing, planning, revising and preparing scripts for production.'),
        node('p', 'Copyright (c) 2026 Playtime Studio. All rights reserved. Proprietary and confidential.')
      );
      S.dialog('About Slate', body);
    }

    function welcome() {
      const box = node('dialog', '', 'welcome');
      box.setAttribute('aria-label', 'Welcome to Slate');
      const intro = node('div', '', 'welcome-intro');
      const mark = node('span', '', 'app-logo welcome-logo');
      mark.append(icon('logo'));
      const actions = node('div', '', 'welcome-actions');
      for (const [label, glyph, command] of [['New screenplay', 'new', 'templates'], ['Open a file', 'import', 'import'], ['Shortcuts', 'shortcuts', 'shortcuts']]) {
        const button = node('button', '', 'welcome-action');
        button.type = 'button';
        button.append(icon(glyph), node('span', label));
        button.onclick = () => {
          box.close();
          S.run(command);
        };
        actions.append(button);
      }
      const show = node('label', '', 'welcome-launch');
      const check = node('input');
      check.type = 'checkbox';
      check.checked = launch.show;
      check.onchange = () => {
        launch.show = check.checked;
        remember('slate-welcome', launch);
      };
      show.append(check, 'Show this window when Slate starts');
      intro.append(mark, node('h2', 'Welcome to Slate'), node('p', 'Screenwriting studio'), actions, show);

      const recent = node('div', '', 'welcome-recent');
      const sceneCount = S.scenes().length;
      const draft = node('button', '', 'welcome-draft');
      draft.type = 'button';
      draft.append(node('strong', S.state.title), node('span', sceneCount + (sceneCount === 1 ? ' scene · ' : ' scenes · ') + S.wordCount().toLocaleString() + ' words'));
      draft.onclick = () => box.close();
      const close = node('button', 'Continue writing', 'primary');
      close.type = 'button';
      close.onclick = () => box.close();
      recent.append(node('h3', 'Current draft'), draft, close);

      box.append(intro, recent);
      box.addEventListener('close', () => box.remove(), { once: true });
      document.body.append(box);
      box.showModal();
      close.focus();
    }

    S.register('add-scene', () => document.querySelector('#addScene').click());
    S.register('add-note', () => {
      if (!panelState.notes) togglePanel('notes');
      document.querySelector('#addNote').click();
    });
    S.register('toggle-navigator', () => togglePanel('navigator'));
    S.register('toggle-notes', () => togglePanel('notes'));
    S.register('shortcuts', shortcuts);
    S.register('about', about);
    S.register('welcome', welcome);

    const zoom = document.querySelector('#zoom');
    zoom.addEventListener('input', () => document.querySelector('#zoomLabel').textContent = Math.round(zoom.value * 100) + '%');

    const editor = document.querySelector('#editor');
    editor.addEventListener('focusin', updateStatus);
    S.onPaginate = updateStatus;
    document.querySelector('#zoomFit').onclick = () => {
      const canvas = document.querySelector('#canvas');
      const paper = document.querySelector('#paper');
      zoom.value = Math.max(0.5, Math.min(2, (canvas.clientWidth - 60) / paper.offsetWidth));
      zoom.dispatchEvent(new Event('input'));
    };

    applyPanels();
    updateStatus();
    if (launch.show) welcome();
  });
})();
