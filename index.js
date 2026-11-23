const noStore = { 'Cache-Control': 'no-store' };
const json = (data, status = 200) => Response.json(data, { status, headers: noStore });
const documentLimit = 1_500_000;

async function payload(request, limit = documentLimit) {
  const reader = request.body?.getReader();
  if (!reader) return null;
  const chunks = [];
  let length = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      length += value.byteLength;
      if (length > limit) {
        await reader.cancel();
        return null;
      }
      chunks.push(value);
    }
    return JSON.parse(await new Blob(chunks).text());
  } catch {
    return null;
  }
}

function validDocument(value) {
  return value && typeof value.title === 'string' && value.title.length <= 500 &&
    Array.isArray(value.notes) && Array.isArray(value.beats) && Array.isArray(value.blocks) &&
    value.blocks.length > 0 && value.blocks.length <= 30000 && value.blocks.every(block =>
      Array.isArray(block) && typeof block[0] === 'string' && typeof block[1] === 'string' && typeof block[3] === 'string');
}

async function handleRooms(request, env, url) {
  const user = request.headers.get('oai-authenticated-user-id');
  if (!user) return json({ error: 'Sign in to this Site to use collaboration.' }, 401);
  if (!env.DB) return json({ error: 'Collaboration storage is unavailable.' }, 503);
  if (request.method !== 'GET' && request.headers.get('origin') !== url.origin) {
    return json({ error: 'This request must come from Slate.' }, 403);
  }
  const db = env.DB;
  if (url.pathname === '/api/rooms' && request.method === 'POST') {
    const data = await payload(request);
    if (!validDocument(data?.document)) return json({ error: 'The screenplay is invalid or too large to share.' }, 400);
    const code = crypto.randomUUID().replaceAll('-', '');
    await db.prepare('INSERT INTO slate_rooms (code, owner_id, document, updated_at) VALUES (?, ?, ?, ?)')
      .bind(code, user, JSON.stringify(data.document), Date.now()).run();
    return json({ code, version: 1 }, 201);
  }
  const match = /^\/api\/rooms\/([a-f0-9]{32})(\/chat)?$/.exec(url.pathname);
  if (!match) return json({ error: 'Session not found.' }, 404);
  const [, code, chat] = match;
  const room = await db.prepare('SELECT owner_id, version FROM slate_rooms WHERE code = ?').bind(code).first();
  if (!room) return json({ error: 'Session not found or closed.' }, 404);
  if (request.method === 'GET' && !chat) {
    const version = Number(url.searchParams.get('version'));
    if (version === room.version) return json({ version });
    const latest = await db.prepare('SELECT document, version FROM slate_rooms WHERE code = ?').bind(code).first();
    if (!latest) return json({ error: 'Session closed.' }, 404);
    return json({ version: latest.version, document: JSON.parse(latest.document) });
  }
  if (request.method === 'PUT' && !chat) {
    const data = await payload(request);
    if (!validDocument(data?.document) || !Number.isSafeInteger(data.version)) {
      return json({ error: 'The screenplay is invalid or too large to share.' }, 400);
    }
    const result = await db.prepare(
      'UPDATE slate_rooms SET document = ?, version = version + 1, updated_at = ? WHERE code = ? AND version = ?'
    ).bind(JSON.stringify(data.document), Date.now(), code, data.version).run();
    if (!result.meta.changes) return json({ error: 'The shared draft has newer changes.' }, 409);
    return json({ version: data.version + 1 });
  }
  if (request.method === 'DELETE' && !chat) {
    if (room.owner_id !== user) return json({ error: 'Only the host can close this session.' }, 403);
    await db.batch([
      db.prepare('DELETE FROM slate_messages WHERE room_code = ?').bind(code),
      db.prepare('DELETE FROM slate_rooms WHERE code = ? AND owner_id = ?').bind(code, user)
    ]);
    return json({ closed: true });
  }
  if (request.method === 'GET' && chat) {
    const { results } = await db.prepare(
      'SELECT author, message, sent_at FROM slate_messages WHERE room_code = ? ORDER BY id DESC LIMIT 40'
    ).bind(code).all();
    return json({ messages: results.reverse() });
  }
  if (request.method === 'POST' && chat) {
    const { message, author } = await payload(request, 4096) ?? {};
    if (typeof message !== 'string' || !message.trim() || message.length > 500) {
      return json({ error: 'Enter a message of up to 500 characters.' }, 400);
    }
    const name = typeof author === 'string' && author.trim() ? author.trim().slice(0, 40) : 'Writer';
    await db.batch([
      db.prepare('INSERT INTO slate_messages (room_code, author, message, sent_at) VALUES (?, ?, ?, ?)')
        .bind(code, name, message.trim(), Date.now()),
      db.prepare('DELETE FROM slate_messages WHERE room_code = ? AND id NOT IN (SELECT id FROM slate_messages WHERE room_code = ? ORDER BY id DESC LIMIT 100)')
        .bind(code, code)
    ]);
    return json({ sent: true }, 201);
  }
  return json({ error: 'Unsupported request.' }, 405);
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname.startsWith('/api/')) {
      try { return await handleRooms(request, env, url); }
      catch { return json({ error: 'Could not reach collaboration storage.' }, 503); }
    }
    const file = assets[url.pathname === '/' ? '/index.html' : url.pathname];
    if (!file || !Array.isArray(file)) return new Response('Page not found', { status: 404 });
    const [type, data] = file;
    const bytes = Uint8Array.from(atob(data), character => character.charCodeAt(0));
    return new Response(bytes, {
      headers: { 'Content-Type': type, 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' }
    });
  }
};
