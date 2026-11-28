# Writes THIRD-PARTY-NOTICES.txt from the crates in the Windows build and Slate's bundled assets.
import json, os, subprocess

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
ASSETS = os.path.join(ROOT, 'crates', 'slate-app', 'assets')

meta = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-gnu', '--locked'], cwd=ROOT))
packages = {p['id']: p for p in meta['packages']}
nodes = {n['id']: n for n in meta['resolve']['nodes']}
workspace = set(meta['workspace_members'])

used, queue = set(), [m for m in workspace if packages[m]['name'] == 'slate']
while queue:
    current = queue.pop()
    for dep in nodes[current]['deps']:
        if any(kind['kind'] is None for kind in dep['dep_kinds']) and dep['pkg'] not in used:
            used.add(dep['pkg'])
            queue.append(dep['pkg'])
used -= workspace

def license_texts(package):
    folder = os.path.dirname(package['manifest_path'])
    found = []
    for name in sorted(os.listdir(folder)):
        upper = name.upper()
        if upper.startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE')) and os.path.isfile(os.path.join(folder, name)):
            found.append(open(os.path.join(folder, name), encoding='utf8', errors='replace').read().strip())
    if package.get('license_file'):
        path = os.path.join(folder, package['license_file'])
        if os.path.isfile(path):
            text = open(path, encoding='utf8', errors='replace').read().strip()
            if text not in found:
                found.append(text)
    return found

groups = {}
for package in sorted((packages[i] for i in used), key=lambda p: (p['name'].lower(), p['version'])):
    texts = license_texts(package)
    key = '\n\n'.join(texts) if texts else f"Licensed under {package.get('license') or 'its own terms'}; no license file is included in the published crate."
    groups.setdefault(key, []).append(f"{package['name']} {package['version']} ({package.get('license') or 'see text'})")

out = ['Slate third-party notices', '', 'Slate includes the following software and assets. Each is used under the license shown.', '']
out += ['=' * 72, 'Courier Prime font', '=' * 72, open(os.path.join(ASSETS, 'CourierPrime-LICENSE.txt'), encoding='utf8').read().strip(), '']
out += ['=' * 72, 'English spelling dictionary (SCOWL, via Hunspell)', '=' * 72, open(os.path.join(ASSETS, 'en_US-LICENSE.txt'), encoding='utf8').read().strip(), '']
for text, names in groups.items():
    out += ['=' * 72] + names + ['=' * 72, text, '']

DICTIONARIES = os.path.join(ROOT, 'crates', 'slate-app', 'dictionaries')
out += ['', '=' * 72, 'Spelling dictionaries for English (UK), Spanish, French, German and Tagalog', '=' * 72, """These dictionaries are separate files in the "dictionaries" folder beside Slate.exe. Slate reads them only to check spelling and does not change them. Each one's license file is in that folder with it, and the license texts are copied there too.

- English (UK), en_GB: SCOWL and Hunspell, MIT and BSD style licenses; its notice follows.
- Spanish, es: Diccionario para corrección ortográfica en español (RLA-ES), used under the Mozilla Public License 1.1 (it is offered under GPL-3.0, LGPL-3.0 or MPL-1.1); the MPL 1.1 text follows.
- French, fr: Dictionnaires orthographiques français by Olivier R. (Grammalecte), Mozilla Public License 2.0, printed earlier in this file.
- German, de: igerman98, Copyright (C) 1999-2016 Björn Jacke, used under the GNU General Public License version 2 (it is offered under version 2 or 3), printed earlier in this file.
- Tagalog, tl: tl-wordlist, Copyright 2004 Kevin P. Scannell, 2004 Ramil Sagum, 2004-2007 Jan Alonzo, GNU General Public License version 2 or later, used under version 2, printed earlier in this file. Converted from ISO-8859-1 to UTF-8 text; no words were changed. Source: https://github.com/jmalonzo/tl-wordlist

The source of each dictionary is the dictionary file itself.""", '']
for title, name in [('English (UK) dictionary notice', 'en_GB-LICENSE.txt'), ('Spanish dictionary notice', 'es-LICENSE.txt'), ('French dictionary notice', 'fr-LICENSE.txt'), ('German dictionary notice', 'de-LICENSE.txt'), ('Tagalog dictionary notice', 'tl-LICENSE.txt'), ('Mozilla Public License 1.1 (for the Spanish dictionary)', 'MPL-1.1-LICENSE.txt')]:
    out += ['=' * 72, title, '=' * 72, open(os.path.join(DICTIONARIES, name), encoding='utf8', errors='replace').read().strip(), '']
open(os.path.join(ROOT, 'THIRD-PARTY-NOTICES.txt'), 'w', encoding='utf8', newline='\n').write('\n'.join(out))
print(f'Wrote THIRD-PARTY-NOTICES.txt for {len(used)} crates in {len(groups)} license groups')
