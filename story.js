(() => {
  const slate = window.Slate;
  const colors = {
    Fern: '#42735c', Amber: '#a6702a', Sky: '#4c7294',
    Plum: '#84638c', Rose: '#a85f6b', Slate: '#63717a'
  };
  const views = { board: 'Beat board', outline: 'Outline', structure: 'Structure', flow: 'Flow', archive: 'Boneyard' };
  let activeView = 'board';
  let draggedBeat = null;
  let editingDialog = null;

  function element(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function button(label, action, className = '') {
    const node = element('button', className, label);
    node.type = 'button';
    node.onclick = action;
    return node;
  }

  function prepare(state) {
    state.beats ??= [];
    state.structure ??= [
      { id: 'act-one', name: 'Act I', page: 1 },
      { id: 'act-two', name: 'Act II', page: 26 },
      { id: 'act-three', name: 'Act III', page: 81 }
    ];
    for (const beat of state.beats) {
      beat.id ||= slate.uid();
      beat.title ??= 'Untitled beat';
      beat.text ??= '';
      beat.color ??= 'Fern';
      beat.links = Array.isArray(beat.links) ? beat.links : [];
    }
  }

  function editBeat(id, change) {
    slate.commit(state => {
      const beat = state.beats.find(beat => beat.id === id);
      if (beat) change(beat);
    });
  }

  function goToView(view) {
    activeView = view;
    slate.setView('board');
  }

  function labeled(label, control) {
    const field = element('label', 'story-field');
    field.append(element('span', '', label), control);
    return field;
  }

  function select(items, current) {
    const control = element('select');
    for (const [value, label] of items) control.add(new Option(label, value));
    control.value = current || '';
    return control;
  }

  function openForm(title, body, submitMessage, onSubmit) {
    const form = element('form', 'story-form');
    const submit = element('button', 'primary', submitMessage);
    submit.type = 'submit';
    form.append(body, submit);
    const dialog = slate.dialog(title, form);
    form.onsubmit = event => {
      event.preventDefault();
      onSubmit();
      dialog.close();
    };
    return dialog;
  }

  function editBeatDialog(beat = null) {
    if (editingDialog?.open) return;
    prepare(slate.state);
    const body = element('div', 'story-form-body');
    const header = element('input');
    header.required = true;
    header.maxLength = 130;
    header.placeholder = 'Name this moment';
    header.value = beat?.title || '';
    const details = element('textarea');
    details.value = beat?.text || '';
    details.rows = 5;
    const sections = orderedSections();
    const act = select([['', 'Unassigned'], ...sections.map(s => [s.id, s.name])], beat?.act);
    const color = select(Object.keys(colors).map(c => [c, c]), beat?.color || 'Fern');
    const page = element('input');
    page.type = 'number';
    page.min = '1';
    page.max = '9999';
    page.placeholder = 'Optional';
    page.value = beat?.page || '';
    const scene = select([['', 'No linked scene'], ...slate.scenes().map(s => [s.id, s.title])], beat?.scene);
    const row = element('div', 'story-fields-grid');
    row.append(labeled('Section', act), labeled('Card color', color), labeled('Target page', page), labeled('Linked scene', scene));
    body.append(labeled('Beat title', header), labeled('Description', details), row);
    const options = slate.state.beats.filter(b => !b.archived && b.id !== beat?.id);
    const connectors = element('fieldset', 'story-connectors');
    if (options.length) {
      connectors.append(element('legend', '', 'Connect to beats'));
      for (const option of options) {
        const label = element('label');
        const box = element('input');
        box.type = 'checkbox';
        box.value = option.id;
        box.checked = beat?.links.includes(option.id) || false;
        label.append(box, element('span', '', option.title));
        connectors.append(label);
      }
      body.append(connectors);
    }
    editingDialog = openForm(beat ? 'Edit beat' : 'Add beat', body, beat ? 'Save beat' : 'Add beat', () => {
      const hiddenLinks = (beat?.links || []).filter(link => !options.some(option => option.id === link));
      const record = {
        title: header.value.trim() || 'Untitled beat', text: details.value.trim(),
        act: act.value, scene: scene.value, color: color.value, page: Number(page.value) || null,
        links: [...hiddenLinks, ...Array.from(connectors.querySelectorAll(':checked'), box => box.value)]
      };
      if (beat) editBeat(beat.id, b => Object.assign(b, record));
      else slate.commit(state => state.beats.push({ id: slate.uid(), ...record }));
    });
    header.focus();
  }

  function orderedSections() {
    return [...slate.state.structure].sort((a, b) => a.page - b.page);
  }

  function editSectionDialog(section = null) {
    const body = element('div', 'story-form-body');
    const name = element('input');
    name.required = true;
    name.maxLength = 70;
    name.value = section?.name || '';
    const page = element('input');
    page.type = 'number';
    page.required = true;
    page.min = '1';
    page.max = '9999';
    page.value = section?.page || '';
    page.oninput = () => page.setCustomValidity('');
    page.onchange = () => {
      const duplicate = slate.state.structure.some(act => act.id !== section?.id && act.page === Number(page.value));
      page.setCustomValidity(duplicate ? 'Another structure line already starts on that page.' : '');
    };
    body.append(labeled('Section name', name), labeled('Starts on page', page));
    openForm(section ? 'Edit structure line' : 'Add structure line', body, section ? 'Save structure line' : 'Add structure line', () => {
      slate.commit(state => {
        const record = { name: name.value.trim() || 'Untitled section', page: Number(page.value) };
        const previous = state.structure.find(act => act.id === section?.id);
        if (previous) Object.assign(previous, record);
        else state.structure.push({ id: slate.uid(), ...record });
      });
    });
    name.focus();
  }

  function canMoveScenes() {
    return !slate.productionSceneLocked?.();
  }

  function moveBeat(from, to) {
    if (from === to) return;
    slate.commit(state => {
      const origin = state.beats.findIndex(b => b.id === from);
      const destination = state.beats.findIndex(b => b.id === to);
      if (origin < 0 || destination < 0) return;
      const [beat] = state.beats.splice(origin, 1);
      state.beats.splice(destination, 0, beat);
    });
    findBeat(from)?.querySelector('button')?.focus();
  }

  function findBeat(beatId) {
    return Array.from(document.querySelectorAll('[data-beat-id]')).find(node => node.dataset.beatId === beatId);
  }

  function jumpToBeat(id) {
    const beat = slate.state.beats.find(b => b.id === id);
    if (!beat) return;
    goToView(beat.archived ? 'archive' : 'board');
    const card = findBeat(id);
    card?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    card?.querySelector('button')?.focus({ preventScroll: true });
  }

  function sendToScript(beat) {
    const body = element('div', 'story-form-body');
    const heading = element('input');
    heading.required = true;
    heading.value = 'INT. LOCATION - DAY';
    const action = element('textarea');
    action.rows = 4;
    action.value = beat.text || beat.title;
    const scenes = slate.scenes();
    const position = select([['', 'End of screenplay'], ...scenes.map(scene => [scene.id, 'Before ' + scene.title])], '');
    if (!canMoveScenes()) position.disabled = true;
    body.append(labeled('Scene heading', heading), labeled('Action', action), labeled('Insert scene', position));
    openForm('Send beat to script', body, 'Insert scene', () => {
      const insertAt = scenes.find(s => s.id === position.value)?.index ?? slate.state.blocks.length;
      const scene = slate.uid();
      slate.commit(state => {
        state.blocks.splice(insertAt, 0, ['Scene Heading', heading.value.trim().toUpperCase(), null, scene], ['Action', action.value.trim()]);
        const saved = state.beats.find(b => b.id === beat.id);
        if (saved) saved.scene = scene;
      });
      slate.goto(insertAt);
      slate.toast('Beat added as a scene');
    });
    heading.select();
  }

  function insertOutlineCue(beat) {
    const scenes = slate.scenes();
    const linked = scenes.find(scene => scene.id === beat.scene);
    const current = scenes.find(scene => slate.current >= scene.index && slate.current < scene.end);
    const target = linked || current;
    const index = target ? target.index + 1 : slate.current + 1;
    const cue = beat.text ? beat.title + '\n' + beat.text : beat.title;
    slate.commit(state => state.blocks.splice(index, 0, ['Outline Action', cue]));
    slate.goto(index);
    slate.toast('Outline cue inserted');
  }

  function beatCard(beat, displayList) {
    const card = element('article', 'beat story-beat');
    card.dataset.beatId = beat.id;
    card.style.setProperty('--beat-color', colors[beat.color] || colors.Fern);
    const tags = element('div', 'story-beat-tags');
    const section = slate.state.structure.find(s => s.id === beat.act);
    if (section) tags.append(element('span', '', section.name));
    if (beat.page) tags.append(element('span', '', 'Page ' + beat.page));
    if (beat.archived) tags.append(element('span', '', 'Archived'));
    const header = element('div', 'story-beat-heading');
    header.append(element('h2', '', beat.title), button('Edit', () => editBeatDialog(beat)));
    card.append(tags, header);
    if (beat.text) card.append(element('p', 'story-beat-text', beat.text));
    const scene = slate.scenes().find(s => s.id === beat.scene);
    if (scene) {
      const linked = button('Scene ' + scene.number + ' · ' + scene.title, () => slate.goto(scene.index), 'story-scene-link');
      card.append(linked);
    }
    const connected = beat.links.map(link => slate.state.beats.find(b => b.id === link)).filter(Boolean);
    if (connected.length) {
      const links = element('div', 'story-flow');
      links.append(element('span', 'story-muted', 'Leads to'));
      connected.forEach(next => links.append(button(next.title, () => jumpToBeat(next.id))));
      card.append(links);
    }
    const controls = element('div', 'story-card-actions');
    if (beat.archived) {
      controls.append(button('Restore', () => editBeat(beat.id, b => { b.archived = false; })));
      controls.append(button('Remove beat', () => {
        if (!confirm('Remove this beat? You can undo the removal in this session.')) return;
        slate.commit(state => {
          state.beats = state.beats.filter(b => b.id !== beat.id);
          state.beats.forEach(b => { b.links = b.links.filter(link => link !== beat.id); });
        });
      }, 'story-quiet'));
    } else {
      controls.append(button(scene ? 'Add as another scene' : 'Send to script', () => sendToScript(beat)));
      controls.append(button('Insert outline cue', () => insertOutlineCue(beat)));
      controls.append(button('Archive', () => editBeat(beat.id, b => { b.archived = true; }), 'story-quiet'));
      const order = element('div', 'story-order');
      const position = displayList.findIndex(b => b.id === beat.id);
      const previous = displayList[position - 1];
      const next = displayList[position + 1];
      const earlier = button('Earlier', () => moveBeat(beat.id, previous.id), 'story-quiet');
      const later = button('Later', () => moveBeat(beat.id, next.id), 'story-quiet');
      earlier.disabled = !previous;
      later.disabled = !next;
      order.append(earlier, later);
      controls.append(order);
      card.draggable = true;
      card.ondragstart = event => {
        if (event.target.closest('button')) return;
        draggedBeat = beat.id;
        event.dataTransfer.effectAllowed = 'move';
        event.dataTransfer.setData('text/plain', beat.id);
        card.classList.add('story-dragging');
      };
      card.ondragover = event => {
        if (!draggedBeat || draggedBeat === beat.id) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = 'move';
        card.classList.add('story-drop');
      };
      card.ondragleave = () => card.classList.remove('story-drop');
      card.ondrop = event => {
        if (!draggedBeat) return;
        event.preventDefault();
        moveBeat(draggedBeat, beat.id);
        draggedBeat = null;
      };
      card.ondragend = () => {
        draggedBeat = null;
        document.querySelectorAll('.story-dragging, .story-drop').forEach(node => node.classList.remove('story-dragging', 'story-drop'));
      };
    }
    card.append(controls);
    return card;
  }

  function boardGrid(archive) {
    const grid = element('div', 'story-beat-grid');
    const beats = slate.state.beats.filter(b => Boolean(b.archived) === archive);
    if (beats.length) beats.forEach(beat => grid.append(beatCard(beat, beats)));
    else grid.append(element('p', 'story-empty', archive ? 'Archived beats appear here.' : 'No beats yet. Add a beat to start planning your story.'));
    return grid;
  }

  function moveScene(scene, previous) {
    if (!canMoveScenes()) {
      slate.toast('Unlock scene numbers before reordering');
      return;
    }
    slate.commit(state => {
      const [first, second] = [scene, previous].sort((a, b) => a.index - b.index);
      const firstBlocks = state.blocks.slice(first.index, first.end);
      const secondBlocks = state.blocks.slice(second.index, second.end);
      state.blocks.splice(first.index, second.end - first.index, ...secondBlocks, ...firstBlocks);
    });
  }

  function scriptOutline() {
    const container = element('section', 'story-panel');
    const bar = element('div', 'story-section-heading');
    bar.append(element('h2', '', 'Script outline'));
    const annotations = element('input');
    annotations.type = 'checkbox';
    annotations.checked = Boolean(slate.state.showOutlineOnScript);
    annotations.onchange = () => slate.commit(state => { state.showOutlineOnScript = annotations.checked; });
    const label = element('label', 'story-toggle');
    label.append(annotations, ' Show linked beats in script');
    bar.append(label);
    container.append(bar);
    const scenes = slate.scenes();
    if (!scenes.length) {
      container.append(element('p', 'story-muted', 'Add a scene to build your script outline.'));
      return container;
    }
    const locked = !canMoveScenes();
    if (locked) container.append(element('p', 'story-muted', 'Unlock scene numbers to reorder scenes.'));
    scenes.forEach((scene, index) => {
      const item = element('div', 'story-outline-item');
      const number = element('span', 'story-muted', String(scene.number));
      const name = button(scene.title, () => slate.goto(scene.index), 'story-outline-scene');
      const group = element('div', 'story-outline-name');
      group.append(name);
      const beats = slate.state.beats.filter(beat => !beat.archived && beat.scene === scene.id);
      if (beats.length) group.append(element('span', 'story-muted', beats.map(beat => beat.title).join(' · ')));
      const earlier = button('Earlier', () => moveScene(scene, scenes[index - 1]));
      const later = button('Later', () => moveScene(scene, scenes[index + 1]));
      earlier.disabled = locked || index === 0;
      later.disabled = locked || index === scenes.length - 1;
      const controls = element('div', 'story-order');
      controls.append(earlier, later);
      item.append(number, group, controls);
      container.append(item);
    });
    return container;
  }

  function outlineView() {
    const wrapper = element('div', 'story-outline-layout');
    const plan = element('section', 'story-panel');
    plan.append(element('h2', '', 'Beat outline'));
    const active = slate.state.beats.filter(b => !b.archived);
    const sections = [...orderedSections(), { id: '', name: 'Unassigned' }];
    for (const section of sections) {
      const group = element('div', 'story-outline-group');
      group.append(element('h3', '', section.name));
      const beats = active.filter(b => (b.act || '') === section.id);
      if (!beats.length) group.append(element('p', 'story-muted', 'No beats'));
      beats.forEach(beat => group.append(button(beat.title, () => jumpToBeat(beat.id), 'story-outline-beat')));
      plan.append(group);
    }
    wrapper.append(plan, scriptOutline());
    return wrapper;
  }

  function flowView() {
    const wrapper = element('section', 'story-panel');
    const bar = element('div', 'story-section-heading');
    bar.append(element('h2', '', 'Beat flow'));
    wrapper.append(bar);
    const active = slate.state.beats.filter(beat => !beat.archived);
    for (const beat of active) {
      const targets = active.filter(connect => beat.links.includes(connect.id));
      if (!targets.length) continue;
      const row = element('div', 'story-flow-row');
      const origin = button(beat.title, () => jumpToBeat(beat.id), 'story-flow-node');
      origin.style.setProperty('--beat-color', colors[beat.color] || colors.Fern);
      const branches = element('div', 'story-flow-branches');
      for (const target of targets) {
        const item = element('div', 'story-flow-branch');
        const connection = element('span', 'story-flow-connection');
        connection.setAttribute('aria-label', 'Leads to');
        const destination = button(target.title, () => jumpToBeat(target.id), 'story-flow-node');
        destination.style.setProperty('--beat-color', colors[target.color] || colors.Fern);
        item.append(connection, destination);
        branches.append(item);
      }
      row.append(origin, branches);
      wrapper.append(row);
    }
    if (wrapper.children.length === 1) {
      wrapper.append(element('p', 'story-muted', 'Edit a beat and connect it to another beat to map the sequence.'));
    }
    return wrapper;
  }

  function structureView() {
    const wrapper = element('section', 'story-panel');
    const bar = element('div', 'story-section-heading');
    bar.append(element('h2', '', 'Page targets'), button('Add line', () => editSectionDialog(), 'primary'));
    wrapper.append(bar);
    const sections = orderedSections();
    const active = slate.state.beats.filter(b => !b.archived);
    const targets = active.filter(beat => beat.page).sort((a, b) => a.page - b.page);
    const scale = Math.max(120, ...sections.map(s => s.page), ...targets.map(b => b.page));
    const timeline = element('div', 'story-timeline');
    timeline.setAttribute('aria-label', 'Structure lines and target pages');
    const track = element('div', 'story-timeline-track');
    for (const section of sections) {
      const marker = button('', () => editSectionDialog(section), 'story-structure-marker');
      marker.style.left = ((section.page - 1) / (scale - 1)) * 100 + '%';
      marker.title = `${section.name} · page ${section.page}`;
      marker.setAttribute('aria-label', marker.title);
      track.append(marker);
    }
    for (const beat of targets) {
      const marker = button('', () => jumpToBeat(beat.id), 'story-page-marker');
      marker.style.left = ((beat.page - 1) / (scale - 1)) * 100 + '%';
      marker.style.backgroundColor = colors[beat.color] || colors.Fern;
      marker.title = `${beat.title} · page ${beat.page}`;
      marker.setAttribute('aria-label', marker.title);
      track.append(marker);
    }
    const bounds = element('div', 'story-timeline-bounds');
    bounds.append(element('span', '', 'Page 1'), element('span', '', 'Page ' + scale));
    timeline.append(track, bounds);
    wrapper.append(timeline);
    sections.forEach(section => {
      const row = element('div', 'story-structure-row');
      const name = element('div');
      name.append(element('strong', '', section.name), element('span', 'story-muted', 'Page ' + section.page));
      const assigned = active.filter(b => b.act === section.id);
      const beats = element('div', 'story-structure-beats');
      assigned.forEach(beat => beats.append(button(beat.title, () => jumpToBeat(beat.id))));
      if (!assigned.length) beats.append(element('span', 'story-muted', 'No beats assigned'));
      const actions = element('div', 'story-order');
      actions.append(button('Edit', () => editSectionDialog(section)), button('Remove line', () => {
        slate.commit(state => {
          state.structure = state.structure.filter(s => s.id !== section.id);
          state.beats.forEach(b => { if (b.act === section.id) b.act = ''; });
        });
      }));
      row.append(name, beats, actions);
      wrapper.append(row);
    });
    return wrapper;
  }

  function showSceneOrder() {
    goToView('outline');
    document.querySelector('.story-outline-layout > section:last-child')?.scrollIntoView({ block: 'nearest' });
  }

  function renderStory() {
    prepare(slate.state);
    const board = document.getElementById('board');
    const cards = document.getElementById('cards');
    if (!board || !cards) return;
    const heading = board.querySelector('.view-heading');
    if (heading) {
      const prefix = heading.querySelector('.small-label');
      if (prefix) prefix.hidden = true;
      const title = heading.querySelector('h1');
      if (title) title.textContent = 'Story planning';
      const subtitle = heading.querySelector('p');
      if (subtitle) subtitle.hidden = true;
    }
    const addBeat = document.getElementById('addBeat');
    if (addBeat) addBeat.onclick = () => editBeatDialog();
    cards.classList.add('story-layout');
    const tabs = element('div', 'story-tabs');
    tabs.setAttribute('aria-label', 'Story planning views');
    for (const [view, label] of Object.entries(views)) {
      const tab = button(label, () => { activeView = view; renderStory(); });
      tab.setAttribute('aria-pressed', String(view === activeView));
      tabs.append(tab);
    }
    let content;
    if (activeView === 'outline') content = outlineView();
    else if (activeView === 'structure') content = structureView();
    else if (activeView === 'flow') content = flowView();
    else content = boardGrid(activeView === 'archive');
    cards.replaceChildren(tabs, content);
  }

  slate.storyDecorate = (paragraph, index) => {
    delete paragraph.dataset.storyOutline;
    const state = slate.state;
    if (!state.showOutlineOnScript || state.blocks[index][0] !== 'Scene Heading') return;
    const scene = slate.paragraphId(index);
    const linked = (state.beats || []).filter(beat => !beat.archived && beat.scene === scene);
    if (linked.length) paragraph.dataset.storyOutline = linked.map(beat => beat.title).join(' · ');
  };
  slate.renderStory = renderStory;
  slate.register('outline', () => goToView('outline'));
  slate.register('beat-board', () => goToView('board'));
  slate.register('structure', () => goToView('structure'));
  slate.register('beat-flow', () => goToView('flow'));
  slate.register('boneyard', () => goToView('archive'));
  slate.register('reorder-scenes', showSceneOrder);
})();
