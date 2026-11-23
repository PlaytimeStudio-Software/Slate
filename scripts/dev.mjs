import { mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { Readable } from 'node:stream';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';

const port = Number(process.env.PORT ?? '4173');
if (!Number.isInteger(port) || port < 1 || port > 65535) {
  throw new Error('PORT must be an integer between 1 and 65535.');
}

const project = new URL('../', import.meta.url);
const source = readFileSync(new URL('dist/server/index.js', project), 'utf8');
// A data URL loads the generated Worker as ESM regardless of package settings.
const { default: worker } = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const stateDirectory = new URL('.slate-data/', project);
mkdirSync(stateDirectory, { recursive: true });
const sqlite = new DatabaseSync(fileURLToPath(new URL('slate.sqlite', stateDirectory)));
sqlite.exec('PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 3000;');

function transaction(operation) {
  sqlite.exec('BEGIN IMMEDIATE');
  try {
    const result = operation();
    sqlite.exec('COMMIT');
    return result;
  } catch (error) {
    sqlite.exec('ROLLBACK');
    throw error;
  }
}

function migrate() {
  sqlite.exec('CREATE TABLE IF NOT EXISTS slate_local_migrations (name TEXT PRIMARY KEY)');
  const directory = new URL('drizzle/', project);
  const files = readdirSync(directory).filter(name => /^\d+[\w-]+\.sql$/.test(name)).sort();
  const exists = sqlite.prepare('SELECT 1 FROM slate_local_migrations WHERE name = ?');
  const record = sqlite.prepare('INSERT INTO slate_local_migrations (name) VALUES (?)');
  for (const file of files) {
    transaction(() => {
      if (exists.get(file)) return;
      sqlite.exec(readFileSync(new URL(file, directory), 'utf8'));
      record.run(file);
    });
  }
}
migrate();

const DB = {
  prepare(sql) {
    const statement = sqlite.prepare(sql);
    return {
      bind(...parameters) {
        return {
          first: async () => statement.get(...parameters) ?? null,
          all: async () => ({ results: statement.all(...parameters) }),
          run: () => ({ meta: statement.run(...parameters) })
        };
      }
    };
  },
  async batch(statements) {
    return transaction(() => statements.map(statement => statement.run()));
  }
};

const allowedOrigins = new Set([
  new URL('http://127.0.0.1:' + port).origin,
  new URL('http://localhost:' + port).origin
]);
const server = createServer(async (incoming, outgoing) => {
  try {
    const host = incoming.headers.host;
    const origin = host && 'http://' + host.toLowerCase();
    if (!allowedOrigins.has(origin) || !incoming.url?.startsWith('/')) {
      outgoing.writeHead(403).end('Slate only accepts localhost requests.');
      return;
    }
    const url = new URL(incoming.url, origin);
    if (url.origin !== origin) {
      outgoing.writeHead(403).end();
      return;
    }
    const headers = new Headers(incoming.headers);
    if (url.pathname.startsWith('/api/') && (
      (headers.has('origin') && headers.get('origin') !== origin) ||
      headers.get('sec-fetch-site') === 'cross-site'
    )) {
      outgoing.writeHead(403).end();
      return;
    }
    // A loopback preview has one demo account. Remote deployments need real identity.
    headers.set('oai-authenticated-user-id', 'slate-local');
    const hasBody = !['GET', 'HEAD'].includes(incoming.method);
    const request = new Request(url, {
      method: incoming.method,
      headers,
      ...(hasBody ? { body: Readable.toWeb(incoming), duplex: 'half' } : {})
    });
    const response = await worker.fetch(request, { DB });
    outgoing.writeHead(response.status, Object.fromEntries(response.headers));
    outgoing.end(incoming.method === 'HEAD' ? undefined : Buffer.from(await response.arrayBuffer()));
  } catch (error) {
    console.error(error.message);
    if (!outgoing.headersSent) outgoing.writeHead(500);
    outgoing.end();
  }
});

server.on('error', error => {
  console.error('Slate could not start: ' + error.message);
  sqlite.close();
  process.exitCode = 1;
});
server.listen(port, '127.0.0.1', () => {
  console.log('Slate is ready at http://127.0.0.1:' + port);
});
function stop() {
  server.close(() => sqlite.close());
}
process.once('SIGINT', stop);
process.once('SIGTERM', stop);
