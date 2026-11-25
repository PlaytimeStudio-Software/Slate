// Signs latest.json for the current version's setup and copies both to Slate's updates folder on Huddle.
// Run on the PC that holds the update signing key: node build/publish-update.cjs
const { createHash, createPrivateKey, createPublicKey, sign } = require('node:crypto')
const { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } = require('node:fs')
const { homedir } = require('node:os')
const { join } = require('node:path')

const root = join(__dirname, '..')
const FOLDER = 'slt-umrlzz831574jlrfktlzi4fv'
const dest = process.env.SLATE_UPDATES_DIR || join('\\\\truenas\\huddle\\updates', FOLDER)
const keyPath = process.env.SLATE_SIGNING_KEY || join(homedir(), '.forge3d-release', 'update-signing-key.pem')
const KEEP = 3

const fail = (message) => {
  console.error(message)
  process.exit(1)
}

if (!existsSync(keyPath)) fail(`No signing key at ${keyPath}. Slate uses the Forge3D update signing key.`)
const key = createPrivateKey(readFileSync(keyPath))
const publicDer = createPublicKey(key).export({ type: 'spki', format: 'der' }).toString('base64')
const builtIn = /const PUBLIC_KEY: &str = "([^"]+)"/.exec(readFileSync(join(root, 'crates', 'slate-app', 'src', 'update.rs'), 'utf8'))?.[1]
if (builtIn !== publicDer && !process.env.SLATE_SIGNING_KEY) fail('The signing key does not match the public key built into Slate (crates/slate-app/src/update.rs), so Slate would refuse this update.')

const version = /^version = "([^"]+)"/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'))[1]
const file = `Slate-Setup-${version}.exe`
const installer = join(root, 'installers', file)
if (!existsSync(installer)) fail(`No installers/${file}. Run build/windows-setup.sh and copy the setup into installers/ first.`)

const changelog = readFileSync(join(root, 'CHANGELOG.md'), 'utf8')
const section = changelog.split(/^## /m).find((part) => part.startsWith(`${version} `))
const notes = section ? section.split('\n').slice(1).join('\n').trim() : ''
if (!notes) fail(`CHANGELOG.md has no entry for ${version}.`)

const sha256 = createHash('sha256').update(readFileSync(installer)).digest('hex')
const signedText = `slate-update:1\n${version}\n${file}\n${sha256}`
const feed = {
  version,
  file,
  size: statSync(installer).size,
  sha256,
  signature: sign(null, Buffer.from(signedText, 'utf8'), key).toString('base64'),
  notes
}

mkdirSync(dest, { recursive: true })
const place = (from, name) => {
  copyFileSync(from, join(dest, `${name}.part`))
  if (statSync(join(dest, `${name}.part`)).size !== statSync(from).size) {
    rmSync(join(dest, `${name}.part`))
    fail(`The copy of ${name} on the server is the wrong size`)
  }
  renameSync(join(dest, `${name}.part`), join(dest, name))
}
place(installer, file)
const feedPath = join(root, 'release', 'latest.json')
mkdirSync(join(root, 'release'), { recursive: true })
writeFileSync(feedPath, JSON.stringify(feed, null, 2))
place(feedPath, 'latest.json')

const order = (name) => /^Slate-Setup-(\d+)\.(\d+)\.(\d+)\.exe$/.exec(name)?.slice(1).map(Number)
const found = readdirSync(dest).filter(order).sort((a, b) => {
  const [x, y] = [order(a), order(b)]
  return y[0] - x[0] || y[1] - x[1] || y[2] - x[2]
})
for (const old of found.slice(KEEP)) rmSync(join(dest, old))
console.log(`Published ${file} and latest.json to ${dest}; kept ${found.slice(0, KEEP).join(', ')}`)
