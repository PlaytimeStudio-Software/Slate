(() => {
  const S = window.Slate;
  const equal = (left, right) => JSON.stringify(left) === JSON.stringify(right);
  let room = null;
  let polling = false;
  let timer;
  let chatPanel;
  let statusPanel;
  let conflictPanel;
  let status = '';

  class SessionError extends Error {
    constructor(message, statusCode) {
      super(message);
      this.statusCode = statusCode;
    }
  }

  async function api(path, method = 'GET', data) {
    const response = await fetch('/api/rooms' + path, {
      method, cache: 'no-store',
      headers: data ? { 'Content-Type': 'application/json' } : undefined,
      body: data ? JSON.stringify(data) : undefined
    });
    const result = await response.json().catch(() => ({}));
    if (!response.ok) throw new SessionError(result.error ?? 'Collaboration service is unavailable.', response.status);
    return result;
  }

  function atom(base, local, remote) {
    if (equal(local, remote) || equal(base, remote)) return { value: local };
    if (equal(base, local)) return { value: remote };
    return { conflict: true };
  }

  function byId(values) {
    return new Map(values.map(block => [block[3], block]));
  }

  function mergeBlocks(base, local, remote) {
    const byBlock = [base, local, remote].map(byId);
    const order = atom(...[base, local, remote].map(array => array.map(block => block[3])));
    if (order.conflict) return order;
    const blocks = [];
    for (const id of new Set([...byBlock[0].keys(), ...byBlock[1].keys(), ...byBlock[2].keys()])) {
      const changed = atom(...byBlock.map(map => map.get(id)));
      if (changed.conflict) return changed;
      if (changed.value) blocks.push(changed.value);
    }
    const changes = byId(blocks);
    return { value: order.value.flatMap(id => changes.has(id) ? [changes.get(id)] : []) };
  }

  function merge(base, local, remote) {
    const combined = {};
    for (const key of new Set([...Object.keys(base), ...Object.keys(local), ...Object.keys(remote)])) {
      let result = atom(base[key], local[key], remote[key]);
      if (result.conflict && key === 'blocks') result = mergeBlocks(base.blocks, local.blocks, remote.blocks);
      if (result.conflict) return null;
      if (result.value !== undefined) combined[key] = result.value;
    }
    return combined;
  }

  function setStatus(message) {
    status = message;
    if (statusPanel) statusPanel.textContent = message;
    if (room) $('#saved').textContent = message;
  }

  function safetyCopy(label) {
    try {
      const key = 'slate-draft-backups';
      const previous = JSON.parse(localStorage.getItem(key) ?? '[]');
      localStorage.setItem(key, JSON.stringify([
        { label, time: Date.now(), data: S.state }, ...previous
      ].slice(0, 15)));
    } catch {
      S.toast('Could not save a local backup. Export a copy first.');
      return false;
    }
    return true;
  }

  function updateDraft(document, version) {
    const combined = merge(room.base, S.state, document);
    if (!combined) {
      room.conflict = { document, version };
      setStatus('Shared draft needs review');
      drawConflict();
      if (!statusPanel) S.toast('Open Live collaboration to resolve overlapping changes');
      return;
    }
    room.base = structuredClone(document);
    room.version = version;
    if (!equal(S.state, combined)) S.replace(combined, { remote: true });
    setStatus(equal(S.state, room.base) ? 'Shared draft up to date' : 'Syncing changes…');
  }

  function release(message) {
    clearInterval(timer);
    room = null;
    $('#saved').textContent = 'Saved on this device';
    status = message;
    if (statusPanel) statusPanel.textContent = message;
    S.toast(message);
  }

  async function tick() {
    if (!room || polling || room.conflict) return;
    polling = true;
    const active = room;
    const path = '/' + active.code;
    try {
      const remote = await api(path + '?version=' + active.version);
      if (room !== active) return;
      if (remote.document) updateDraft(remote.document, remote.version);
      if (active.conflict) return;
      if (!equal(active.base, S.state)) {
        const snapshot = structuredClone(S.state);
        const saved = await api(path, 'PUT', { version: active.version, document: snapshot });
        if (room !== active) return;
        active.base = snapshot;
        active.version = saved.version;
      }
      setStatus('Shared draft up to date');
      if (chatPanel) showChat((await api(path + '/chat')).messages);
    } catch (error) {
      if (room !== active) return;
      if (error.statusCode === 404) release('Session closed · local draft kept');
      else if (error.statusCode === 409) setStatus('Syncing newer shared changes…');
      else setStatus('Sync paused · ' + error.message);
    } finally {
      polling = false;
    }
  }

  function start(code, version, document, host, author) {
    room = { code, version, base: structuredClone(document), host, author, conflict: null };
    clearInterval(timer);
    timer = setInterval(tick, 1800);
    setStatus('Shared draft up to date');
  }

  S.onLocalSave = () => {
    if (!room) return;
    setStatus(room.conflict ? 'Shared draft needs review' : 'Syncing changes…');
  };

  S.newProject = project => {
    if (room) release('Left the session · shared draft kept');
    S.replace(project);
  };

  function element(tag, label, className) {
    const node = document.createElement(tag);
    if (label) node.textContent = label;
    if (className) node.className = className;
    return node;
  }

  function button(label, onClick, className) {
    const control = element('button', label, className);
    control.type = 'button';
    control.onclick = onClick;
    return control;
  }

  function field(label, maxLength) {
    const input = document.createElement('input');
    input.placeholder = label;
    input.setAttribute('aria-label', label);
    input.maxLength = maxLength;
    return input;
  }

  function showChat(messages) {
    if (!chatPanel) return;
    chatPanel.replaceChildren(...messages.map(entry => element('p', entry.author + ' · ' + entry.message)));
    if (!messages.length) chatPanel.append(element('p', 'No messages yet.'));
    chatPanel.scrollTop = chatPanel.scrollHeight;
  }

  function drawConflict() {
    if (!conflictPanel) return;
    conflictPanel.replaceChildren();
    const conflict = room?.conflict;
    if (!conflict) return;
    conflictPanel.append(element('p', 'These edits overlap with the shared draft. Slate saves a local backup before using the shared version.'));
    conflictPanel.append(button('Keep my version in the session', () => {
      room.base = structuredClone(conflict.document);
      room.version = conflict.version;
      room.conflict = null;
      drawConflict();
      tick();
    }), button('Use the shared version', () => {
      if (!safetyCopy('Before resolving shared edits')) return;
      room.conflict = null;
      room.base = structuredClone(conflict.document);
      room.version = conflict.version;
      S.replace(conflict.document, { remote: true });
      setStatus('Shared draft up to date');
      drawConflict();
    }));
  }

  S.register('collaboration', () => {
    const body = element('div');
    if (document.querySelector('meta[name="slate-collaboration"]')?.content === 'disabled') {
      body.append(element('p', 'This GitHub Pages copy supports local editing. Shared drafts and chat are available when Slate runs with its server.'));
      S.dialog('Live collaboration', body);
      return;
    }
    const box = S.dialog('Live collaboration', body);
    function draw() {
      body.replaceChildren();
      statusPanel = element('p', status, 'room-status');
      if (!room) {
        const name = field('Your display name', 40);
        const code = field('Session code', 40);
        const host = button('Share current draft', () => act(host, async () => {
          const document = structuredClone(S.state);
          const result = await api('', 'POST', { document });
          start(result.code, result.version, document, true, name.value.trim() || 'Host');
          draw();
        }), 'primary');
        const join = button('Join session', () => act(join, async () => {
          const value = code.value.trim().toLowerCase().replaceAll('-', '');
          if (!/^[a-f0-9]{32}$/.test(value)) throw new Error('Enter a valid session code.');
          const result = await api('/' + value);
          if (!safetyCopy('Before joining shared draft')) return;
          S.replace(result.document, { remote: true });
          start(value, result.version, result.document, false, name.value.trim() || 'Writer');
          draw();
        }));
        body.append(element('p', 'Share the script and beat board with writers who already have access to this Slate site. Joining saves a local backup of your current draft.'));
        body.append(name, host, code, join, statusPanel);
        return;
      }
      const currentRoom = room;
      const code = element('p', currentRoom.code, 'room-code');
      const copy = button('Copy session code', () => act(copy, async () => {
        await navigator.clipboard.writeText(currentRoom.code);
        S.toast('Session code copied');
      }));
      conflictPanel = element('div');
      chatPanel = element('div', '', 'room-chat');
      const message = field('Message', 500);
      const send = button('Send message', () => act(send, async () => {
        await api('/' + currentRoom.code + '/chat', 'POST', { author: currentRoom.author, message: message.value });
        message.value = '';
        showChat((await api('/' + currentRoom.code + '/chat')).messages);
      }));
      message.onkeydown = event => { if (event.key === 'Enter') send.click(); };
      body.append(element('p', 'Give this code to a writer with access to the site.'), code, copy, statusPanel, conflictPanel,
        element('h3', 'Session chat'), chatPanel, message, send, button('Leave and keep local copy', () => {
          release('Left the session · local draft kept');
          draw();
        }));
      if (currentRoom.host) {
        const close = button('End session for everyone', () => act(close, async () => {
          if (!confirm('End this session and remove its server copy and chat? Everyone keeps their local draft.')) return;
          await api('/' + currentRoom.code, 'DELETE');
          release('Session ended · local draft kept');
          draw();
        }));
        body.append(close);
      }
      drawConflict();
      api('/' + currentRoom.code + '/chat').then(result => showChat(result.messages)).catch(error => setStatus(error.message));
    }
    async function act(control, action) {
      control.disabled = true;
      try { await action(); }
      catch (error) { setStatus(error.message); }
      finally { control.disabled = false; }
    }
    box.addEventListener('close', () => { chatPanel = statusPanel = conflictPanel = null; });
    draw();
  });
})();
