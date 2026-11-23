(() => {
  'use strict';

  const slate = window.Slate;
  const select = (selector) => document.querySelector(selector);
  const moduleUrl = document.currentScript.src;
  const baseTypes = ['Scene Heading', 'Action', 'Character', 'Dialogue', 'Parenthetical', 'Transition'];
  const metadataFields = [
    ['credit', 'Credit', 'Written by'],
    ['author', 'Author', ''],
    ['source', 'Source', ''],
    ['draftDate', 'Draft date', ''],
    ['contact', 'Contact', '']
  ];
  const fieldKeys = new Map(metadataFields.map(([key, name]) => [name.toLowerCase().replaceAll(' ', ''), key]));
  fieldKeys.set('authors', 'author');
  const headingPattern = /^(?:INT\.?\s*\/\s*EXT\.?|EXT\.?\s*\/\s*INT\.?|I\/E\.?|INT\.?|EXT\.?|EST\.?)(?=\s|$)/i;
  const letterInches = 8.5;
  const pageLines = 54;
  const formats = [['fdx', 'Final Draft (.fdx)'], ['fountain', 'Fountain (.fountain)'], ['txt', 'Plain text (.txt)'], ['rtf', 'Rich text (.rtf)'], ['html', 'Print-ready HTML (.html)'], ['json', 'Slate backup (.json)']];

  function make(tag, text, props = {}) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    Object.assign(node, props);
    return node;
  }

  function emptyProject(title) {
    return { title, notes: [], beats: [], blocks: [] };
  }

  function setFormatMetadata(block, metadata) {
    if (Object.keys(metadata).length) block[4] = metadata;
    return block;
  }

  const escapeMarkup = (value) => String(value ?? '').replace(/[&<>"']/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character]);
  const xmlText = (value) => escapeMarkup(value).replace(/[\x00-\x08\x0b\x0c\x0e-\x1f]/g, '').replaceAll('\n', '&#10;');
  const positiveLength = (value) => typeof value === 'string' && value.trim().length > 0;
  const extensions = (title) => title.replace(/[<>:"/\\|?*\u0000-\u001F]/g, '').trim().replace(/[. ]+$/, '') || 'Screenplay';
  const givenType = (type) => /^[\p{L}\p{N}][\p{L}\p{N} ()_.-]{0,60}$/u.test(type) ? type : 'Action';

  function styleMap(value) {
    const words = (value || '').toLowerCase().split(/[+, ]+/);
    return Object.fromEntries(['bold', 'italic', 'underline'].filter((word) => words.includes(word)).map((word) => [word, true]));
  }

  function fdxParagraph(paragraph, extension = {}) {
    const type = paragraph.getAttribute('Type') || 'Action';
    const runs = [...paragraph.children].filter((child) => child.localName === 'Text').map((node) => ({ text: node.textContent, style: styleMap(node.getAttribute('Style')) }));
    const text = runs.map((run) => run.text).join('');
    const commonStyle = ['bold', 'italic', 'underline'].filter((key) => runs.length && runs.every((run) => run.style[key]));
    const emphasis = commonStyle.length ? Object.fromEntries(commonStyle.map((key) => [key, true])) : undefined;
    const metadata = { ...extension };
    if (type !== givenType(type)) metadata.sourceType = type;
    if (paragraph.getAttribute('Alignment') === 'Center') metadata.centered = true;
    if (runs.length > 1) Object.assign(metadata, { runs, original: text, originalStyle: styleString(emphasis) });
    if (paragraph.hasAttribute('Number')) metadata.sceneNumber = paragraph.getAttribute('Number');
    return setFormatMetadata([givenType(type), text, emphasis], metadata);
  }

  function parseFdx(source, project) {
    const xml = new DOMParser().parseFromString(source, 'application/xml');
    if (xml.querySelector('parsererror') || xml.documentElement.localName !== 'FinalDraft') throw new Error('Invalid Final Draft XML');
    const root = xml.documentElement;
    const direct = (node, name) => [...(node?.children || [])].find((child) => child.localName === name);
    const titleContent = direct(direct(root, 'TitlePage'), 'Content');
    const centered = [...(titleContent?.children || [])].filter((line) => line.getAttribute('Alignment') === 'Center');
    const titleLines = centered.map((line) => line.textContent.trim()).filter(Boolean);
    if (titleLines[0]) project.title = titleLines[0];
    const creditIndex = titleLines.findIndex((line, index) => index > 0 && /^(?:written by|by|screenplay by|teleplay by|story by)$/i.test(line));
    if (creditIndex !== -1) {
      project.titlePage = { credit: titleLines[creditIndex], author: titleLines[creditIndex + 1] || '' };
      if (titleLines.length > creditIndex + 2) project.titlePage.source = titleLines.slice(creditIndex + 2).join('\n');
    } else if (titleLines[1]) project.titlePage = { author: titleLines[1], source: titleLines.slice(2).join('\n') };
    const uncentered = [...(titleContent?.children || [])].filter((line) => line.getAttribute('Alignment') !== 'Center').map((line) => line.textContent.trim()).filter(Boolean);
    if (uncentered.length) {
      const draftDate = uncentered.at(-1).match(/^(?:Draft date:\s*)(.+)$/i)?.[1];
      project.titlePage = { ...project.titlePage, contact: (draftDate ? uncentered.slice(0, -1) : uncentered).join('\n') };
      if (draftDate) project.titlePage.draftDate = draftDate;
    }
    const content = direct(root, 'Content');
    for (const paragraph of [...(content?.children || [])].filter((child) => child.localName === 'Paragraph')) {
      const dual = direct(paragraph, 'DualDialogue');
      if (!dual) project.blocks.push(fdxParagraph(paragraph));
      else {
        let characterCount = 0;
        for (const line of [...dual.children].filter((child) => child.localName === 'Paragraph')) {
          const isDualCue = line.getAttribute('Type') === 'Character' && ++characterCount === 2;
          project.blocks.push(fdxParagraph(line, isDualCue ? { dual: true } : {}));
        }
      }
    }
    return project;
  }

  function parseWholeEmphasis(value) {
    const style = {};
    let text = value;
    for (const [pattern, styles] of [[/^_([\s\S]+)_$/, ['underline']], [/^\*\*\*([\s\S]+)\*\*\*$/, ['bold', 'italic']], [/^\*\*([\s\S]+)\*\*$/, ['bold']], [/^\*([^*][\s\S]*)\*$/, ['italic']], [/^_([\s\S]+)_$/, ['underline']]]) {
      const match = text.match(pattern);
      if (match) {
        text = match[1];
        for (const name of styles) style[name] = true;
      }
    }
    return [text.replace(/\\([\\*_])/g, '$1'), Object.keys(style).length ? style : undefined];
  }

  function parseFountain(source, project) {
    const lines = source.replace(/^\uFEFF/, '').replace(/\/\*[\s\S]*?\*\//g, '').split(/\r?\n/);
    const fields = {};
    let offset = 0;
    let currentField;
    for (; offset < lines.length; offset += 1) {
      const match = lines[offset].match(/^([\w ]+):\s*(.*)$/);
      const key = match?.[1].toLowerCase().replaceAll(' ', '');
      const supported = key === 'title' ? 'title' : fieldKeys.get(key);
      if (supported) {
        fields[supported] = match[2];
        currentField = supported;
      } else if (/^\s+\S/.test(lines[offset]) && currentField) fields[currentField] = [fields[currentField], lines[offset].trim()].filter(Boolean).join('\n');
      else break;
    }
    if (offset) {
      if (fields.title) project.title = fields.title;
      delete fields.title;
      if (Object.keys(fields).length) project.titlePage = fields;
    }
    let dialogue = false;
    let previousBlank = true;
    const push = (type, value, metadata = {}) => {
      const [text, style] = parseWholeEmphasis(value);
      project.blocks.push(setFormatMetadata([type, text, style], metadata));
    };
    for (let index = offset; index < lines.length; index += 1) {
      const raw = lines[index];
      let line = raw.trim();
      if (!line) {
        if (dialogue && /^ {2,}$/.test(raw)) push('Dialogue', '');
        else dialogue = false;
        previousBlank = !dialogue;
        continue;
      }
      const next = lines[index + 1]?.trim() || '';
      if (line.startsWith('[[') && line.endsWith(']]')) {
        project.notes.push(line.slice(2, -2).trim());
        continue;
      }
      if (/^={3,}$/.test(line)) {
        push('Action', '', { pageBreak: true });
        dialogue = false;
        previousBlank = true;
        continue;
      }
      if (/^#{1,6}\s+/.test(line)) {
        project.beats.push({ title: line.replace(/^#+\s+/, ''), text: '' });
        continue;
      }
      if (/^=\s*\S/.test(line) && project.beats.length) {
        const beat = project.beats.at(-1);
        beat.text = [beat.text, line.replace(/^=\s*/, '')].filter(Boolean).join('\n');
        continue;
      }
      if (dialogue && !previousBlank) {
        push(/^\(.+\)$/.test(parseWholeEmphasis(line)[0]) ? 'Parenthetical' : 'Dialogue', line);
      } else if (line.startsWith('!')) {
        push('Action', raw.replace(/^\s*!/, ''));
        dialogue = false;
      } else if (headingPattern.test(line) || /^\.(?!\.)\S/.test(line)) {
        const number = line.match(/\s+#([\w.-]+)#$/);
        if (number) line = line.slice(0, number.index);
        push('Scene Heading', line.replace(/^\./, ''), number ? { sceneNumber: number[1] } : {});
        dialogue = false;
      } else if (line.startsWith('>') && line.endsWith('<')) {
        push('Action', line.slice(1, -1).trim(), { centered: true });
        dialogue = false;
      } else if (line.startsWith('>') || (previousBlank && !next && /TO:$/.test(line) && line === line.toUpperCase())) {
        push('Transition', line.replace(/^>\s*/, ''));
        dialogue = false;
      } else if (line.startsWith('@') || (previousBlank && next && /^[\p{Lu}\d][\p{Lu}\d .’'_-]*(?:\s*\([^)]*\))?\s*\^?$/u.test(line) && /\p{Lu}/u.test(line))) {
        const dual = line.endsWith('^');
        push('Character', line.replace(/^@/, '').replace(/\s*\^$/, ''), dual ? { dual: true } : {});
        dialogue = true;
      } else {
        push('Action', raw.replace(/\t/g, '    '));
      }
      previousBlank = false;
    }
    return project;
  }

  function styleString(style = {}) {
    return ['bold', 'italic', 'underline'].filter((key) => style?.[key]).map((key) => key[0].toUpperCase() + key.slice(1)).join('+');
  }

  const exportCase = (type, text) => ['Scene Heading', 'Character', 'Transition', 'Shot'].includes(type) ? text.toUpperCase() : text;

  function formatFdx(project) {
    const paragraphXml = (type, runs, options = {}) => {
      const attrs = Object.entries(options).map(([name, value]) => ` ${name}="${xmlText(value)}"`).join('');
      return `<Paragraph Type="${xmlText(type)}"${attrs}>${runs.map(({text, style}) => `<Text${styleString(style) ? ` Style="${styleString(style)}"` : ''}>${xmlText(text)}</Text>`).join('')}</Paragraph>`;
    };
    const output = [];
    let lastSpeech = -1;
    let dualSpeech = false;
    for (let index = 0; index < project.blocks.length; index += 1) {
      const [type, typed, style, , metadata = {}] = project.blocks[index];
      const text = exportCase(type, typed);
      if (metadata.pageBreak) continue;
      if (type === 'Character' && !metadata.dual) {
        if (dualSpeech) output.push('</DualDialogue></Paragraph>');
        lastSpeech = output.length;
        dualSpeech = false;
      } else if (type === 'Character' && metadata.dual && lastSpeech >= 0 && !dualSpeech) {
        output.splice(lastSpeech, 0, '<Paragraph><DualDialogue>');
        dualSpeech = true;
      } else if (!['Character', 'Dialogue', 'Parenthetical'].includes(type)) {
        if (dualSpeech) output.push('</DualDialogue></Paragraph>');
        lastSpeech = -1;
        dualSpeech = false;
      }
      const runs = metadata.original === text && metadata.originalStyle === styleString(style) && metadata.runs?.length ? metadata.runs : [{ text, style }];
      const sourceType = baseTypes.includes(type) && type !== 'Action' ? type : metadata.sourceType || type;
      const number = type === 'Scene Heading' && availableSceneNumber(index, metadata);
      output.push(paragraphXml(sourceType, runs, number ? { Number: number } : metadata.centered ? { Alignment: 'Center' } : {}));
    }
    if (dualSpeech) output.push('</DualDialogue></Paragraph>');
    const { credit, author, source, contact, draftDate } = project.titlePage || {};
    let titlePage = '';
    if (project.titlePage) {
      const rows = [[project.title, 'Center'], [credit || (author ? 'Written by' : ''), 'Center'], [author, 'Center'], [source, 'Center'], [contact, 'Left'], [draftDate ? `Draft date: ${draftDate}` : '', 'Left']].filter(([text]) => positiveLength(text));
      titlePage = `<TitlePage><Content>${rows.map(([text, alignment]) => paragraphXml('General', [{ text }], { Alignment: alignment })).join('')}</Content></TitlePage>`;
    }
    return `<?xml version="1.0" encoding="UTF-8" standalone="no"?>\n<FinalDraft DocumentType="Script" Template="No" Version="1">${titlePage}<Content>${output.join('\n')}</Content></FinalDraft>`;
  }

  function fountainEmphasis(text, style = {}) {
    let value = text.replace(/[\\*_]/g, '\\$&');
    const stars = '*'.repeat((style?.bold ? 2 : 0) + (style?.italic ? 1 : 0));
    if (value && stars) value = stars + value + stars;
    return value && style?.underline ? `_${value}_` : value;
  }

  function formatFountain(project) {
    const titlePage = [`Title: ${project.title.replaceAll('\n', ' ')}`];
    const meta = project.titlePage || {};
    for (const [key, label] of metadataFields) {
      if (positiveLength(meta[key])) titlePage.push(meta[key].includes('\n') ? `${label}:\n    ${meta[key].replaceAll('\n', '\n    ')}` : `${label}: ${meta[key]}`);
    }
    const chunks = [];
    let speech = null;
    for (let index = 0; index < project.blocks.length; index += 1) {
      const [type, typed, style, , metadata = {}] = project.blocks[index];
      const text = exportCase(type, typed);
      if (metadata.pageBreak) chunks.push('===');
      else if (type === 'Character') {
        speech = [`@${fountainEmphasis(text, style)}${metadata.dual ? ' ^' : ''}`];
        chunks.push(speech);
        continue;
      } else if (speech && type === 'Dialogue') {
        speech.push(fountainEmphasis(text, style) || '  ');
        continue;
      } else if (speech && type === 'Parenthetical') {
        const wrapped = text.startsWith('(') && text.endsWith(')') ? text : `(${text})`;
        speech.push(fountainEmphasis(wrapped, style));
        continue;
      } else if (type === 'Scene Heading') {
        const number = availableSceneNumber(index, metadata);
        chunks.push(`.${fountainEmphasis(text, style)}${number ? ` #${number}#` : ''}`);
      } else if (type === 'Transition') chunks.push(`> ${fountainEmphasis(text, style)}`);
      else if (metadata.centered) chunks.push(`> ${fountainEmphasis(text, style)} <`);
      else chunks.push(`!${fountainEmphasis(text, style)}`);
      speech = null;
    }
    const outline = (project.beats || []).filter((beat) => !beat.archived).flatMap((beat) => [
      `# ${String(beat.title || 'Beat').replaceAll('\n', ' ')}`,
      ...String(beat.text || '').split('\n').filter(Boolean).map((line) => `= ${line}`)
    ]);
    const notes = (project.notes || []).filter(positiveLength).map((note) => `[[${note.replaceAll('\n', ' ').replaceAll(']]', '] ]')}]]`);
    const script = chunks.map((chunk) => Array.isArray(chunk) ? chunk.join('\n') : chunk).join('\n\n');
    return [titlePage.join('\n'), outline.join('\n'), script, notes.join('\n')].filter(Boolean).join('\n\n') + '\n';
  }

  function availableSceneNumber(index, metadata) {
    return slate.productionSceneLabel?.(index) || metadata.sceneNumber || '';
  }

  async function textFromPdf(file) {
    const library = await import(new URL('vendor/pdf.min.mjs', moduleUrl).href);
    library.GlobalWorkerOptions.workerSrc = new URL('vendor/pdf.worker.min.mjs', moduleUrl).href;
    const loading = library.getDocument({ data: new Uint8Array(await file.arrayBuffer()), isEvalSupported: false, useWasm: false, useSystemFonts: true });
    try {
      const pdf = await loading.promise;
      const output = [];
      for (let number = 1; number <= pdf.numPages; number += 1) {
        const page = await pdf.getPage(number);
        const content = await page.getTextContent();
        const rows = [];
        let fontHeight = 12;
        for (const item of content.items) {
          if (!item.str?.trim()) continue;
          const [, , , height, x, y] = item.transform;
          fontHeight = Math.abs(height) || fontHeight;
          let row = rows.find((line) => Math.abs(line.y - y) < 2);
          if (!row) {
            row = { y, items: [] };
            rows.push(row);
          }
          row.items.push({ x, width: item.width, value: item.str });
        }
        rows.sort((left, right) => right.y - left.y);
        for (const row of rows) {
          row.items.sort((left, right) => left.x - right.x);
          row.x = row.items[0].x;
          let right = row.x;
          row.raw = row.items.map((item) => {
            const space = item.x - right > 2 ? ' ' : '';
            right = item.x + item.width;
            return space + item.value;
          }).join('').trim();
        }
        const [, , pageWidth] = page.view;
        const lines = rows.filter((row) => !(/^\d+[A-Z]?\.?$/.test(row.raw) && row.x > pageWidth * 0.7));
        if (!lines.length) continue;
        for (const row of lines) {
          if (row.items.length > 1 && /^[\dA-Z.-]{1,8}$/i.test(row.items[0].value.trim()) && headingPattern.test(row.items[1].value.trim())) {
            row.x = row.items[1].x;
            row.raw = row.raw.replace(/^\S+\s+/, '');
          }
        }
        const left = Math.min(...lines.map((line) => line.x));
        let prior = null;
        let inSpeech = false;
        let paragraph = null;
        const flush = () => {
          if (paragraph) output.push(paragraph.prefix + paragraph.lines.join(' '));
          paragraph = null;
        };
        const appendLine = (prefix, value, follows) => {
          if (!follows || paragraph?.prefix !== prefix) flush();
          paragraph ||= { prefix, lines: [] };
          paragraph.lines.push(value);
        };
        for (let index = 0; index < lines.length; index += 1) {
          const row = lines[index];
          const next = lines[index + 1];
          const value = row.raw;
          const indent = row.x - left;
          const gap = prior ? prior.y - row.y : 99;
          if (gap > fontHeight * 1.65) inSpeech = false;
          if (headingPattern.test(value)) {
            flush();
            output.push('', `.${value}`, '');
            inSpeech = false;
          } else if (indent > 45 && (/\bTO:$/.test(value) || /^(FADE IN:|FADE OUT\.?|THE END)$/i.test(value))) {
            flush();
            output.push('', `>${value}`, '');
            inSpeech = false;
          } else if (indent > 48 && /^[\p{Lu}\d][\p{Lu}\d .’'_-]*(?:\s*\([^)]*\))?$/u.test(value) && next && next.x < row.x - 5 && row.y - next.y <= fontHeight * 1.75) {
            flush();
            output.push('', `@${value}`);
            inSpeech = true;
          } else if (inSpeech && indent > 22) {
            if (/^\(.+\)$/.test(value)) {
              flush();
              output.push(value);
            } else appendLine('', value, gap < fontHeight * 1.65);
          } else {
            if (gap > fontHeight * 1.65 || inSpeech) {
              flush();
              output.push('');
            }
            appendLine('!', value, gap < fontHeight * 1.65 && prior && Math.abs(prior.x - row.x) < 4);
            inSpeech = false;
          }
          prior = row;
        }
        flush();
        output.push('');
      }
      if (!output.some((line) => line.trim())) throw new Error('This PDF has no selectable text. Run OCR first if it is a scan.');
      return output.join('\n');
    } finally {
      await loading.destroy();
    }
  }

  async function importFile(file) {
    const suffix = file.name.split('.').pop().toLowerCase();
    const project = emptyProject(file.name.replace(/\.[^.]+$/, ''));
    if (suffix === 'pdf') return parseFountain(await textFromPdf(file), project);
    const source = await file.text();
    if (suffix === 'fdx') return parseFdx(source, project);
    if (suffix === 'json') {
      const backup = JSON.parse(source);
      if (!backup || !Array.isArray(backup.blocks) || !backup.blocks.every((block) => typeof block?.[0] === 'string' && typeof block?.[1] === 'string')) throw new Error('Invalid Slate screenplay backup');
      return { ...project, ...backup, title: positiveLength(backup.title) ? backup.title : project.title,
        notes: Array.isArray(backup.notes) ? backup.notes : [], beats: Array.isArray(backup.beats) ? backup.beats : [] };
    }
    if (['txt', 'fountain', 'spmd'].includes(suffix)) return parseFountain(source, project);
    throw new Error('Choose a Final Draft, Fountain, plain text, PDF, or Slate backup file.');
  }

  function screenplaySettings(type, metadata = {}) {
    if (metadata.centered) return { indent: 0, width: 60, align: 'center', space: 1 };
    const settings = {
      Character: { indent: 22, width: 34, space: 0 },
      Dialogue: { indent: 10, width: 36, space: 1 },
      Parenthetical: { indent: 16, width: 29, space: 0 },
      Transition: { indent: 24, width: 36, align: 'right', space: 1 },
      'Scene Heading': { indent: 0, width: 60, space: 1 },
      Shot: { indent: 0, width: 60, space: 1 },
      'Outline Action': { indent: 0, width: 60, space: 1 }
    };
    const custom = slate.state.customElements?.find((entry) => entry.name === type);
    if (custom) {
      const indent = Math.max(0, Math.min(35, Math.round(Number(custom.indent) || 0)));
      return { indent, width: 60 - indent, space: 1, align: custom.align, uppercase: custom.uppercase };
    }
    return settings[type] || { indent: 0, width: 60, space: 1 };
  }

  const speechTypes = ['Dialogue', 'Parenthetical'];
  const speaker = (value) => value.replace(/\s*\([^)]*\)\s*$/g, '').trim().toUpperCase();

  function speechStart(index) {
    const { blocks } = slate.state;
    let start = index;
    while (start > 0 && speechTypes.includes(blocks[start]?.[0])) start -= 1;
    return blocks[start]?.[0] === 'Character' ? start : -1;
  }

  function speechEnd(start) {
    const { blocks } = slate.state;
    let end = start + 1;
    while (end < blocks.length && speechTypes.includes(blocks[end][0])) end += 1;
    return end;
  }

  function dualRole(index) {
    const { blocks } = slate.state;
    const start = speechStart(index);
    if (start < 0) return null;
    if (blocks[start][4]?.dual) {
      const previous = start > 0 ? speechStart(start - 1) : -1;
      return previous >= 0 && !blocks[previous][4]?.dual ? 'right' : null;
    }
    const next = blocks[speechEnd(start)];
    return next?.[0] === 'Character' && next[4]?.dual ? 'left' : null;
  }

  function dualSettings(type, role) {
    const column = role === 'right' ? 32 : 0;
    if (type === 'Character') return { indent: column + 8, width: 20, space: 0 };
    if (type === 'Parenthetical') return { indent: column + 4, width: 20, space: 0 };
    return { indent: column, width: 28, space: 1 };
  }

  function blockSettings(index) {
    const [type, , , , metadata = {}] = slate.state.blocks[index];
    const role = dualRole(index);
    const settings = role ? dualSettings(type, role) : screenplaySettings(type, metadata);
    const insideSpeech = type === 'Dialogue' && slate.state.blocks[index + 1]?.[0] === 'Parenthetical';
    return insideSpeech ? { ...settings, space: 0 } : settings;
  }

  function autoContd(index) {
    if (slate.typing?.contd === false) return false;
    const { blocks } = slate.state;
    const [type, text, , , metadata = {}] = blocks[index];
    if (type !== 'Character' || metadata.dual || !speaker(text) || /\(CONT'?D\.?\)/i.test(text)) return false;
    for (let previous = index - 1; previous >= 0; previous -= 1) {
      if (blocks[previous][0] === 'Scene Heading') return false;
      if (blocks[previous][0] === 'Character') return speaker(blocks[previous][1]) === speaker(text);
    }
    return false;
  }

  function wrapRows(value, width) {
    const rows = [];
    let start = 0;
    for (const raw of value.split('\n')) {
      let line = raw;
      let offset = start;
      while (Array.from(line).length > width) {
        const characters = Array.from(line);
        const first = characters.slice(0, width + 1).join('');
        const space = first.lastIndexOf(' ');
        if (space > 0) {
          rows.push({ text: line.slice(0, space), start: offset });
          const rest = line.slice(space + 1);
          const trimmed = rest.trimStart();
          offset += space + 1 + rest.length - trimmed.length;
          line = trimmed;
        } else {
          const head = characters.slice(0, width).join('');
          rows.push({ text: head, start: offset });
          offset += head.length;
          line = line.slice(head.length);
        }
      }
      rows.push({ text: line, start: offset });
      start += raw.length + 1;
    }
    return rows;
  }

  function wrapWords(value, width) {
    return wrapRows(value.replace(/\t/g, '    '), width).map((row) => row.text);
  }

  function paginate({ includeOutline = false } = {}) {
    const { blocks } = slate.state;
    const pages = [{ number: '1', used: 0, entries: [] }];
    const pageByBlock = [];
    const breaks = [];
    const duals = [];
    const grouped = new Set();
    let page = pages[0];
    let leadingCue;
    let ordinaryNumber = 1;
    let suffixNumber = 0;
    const locks = slate.productionPageLocks?.() || {};
    const hasLocks = Object.keys(locks).length > 0;
    const pageSuffix = (number) => {
      let value = '';
      for (let remaining = number + 1; remaining > 0; remaining = Math.floor((remaining - 1) / 26)) {
        value = String.fromCharCode(65 + ((remaining - 1) % 26)) + value;
      }
      return value;
    };
    const addPage = (lockedLabel, at = {}) => {
      const fill = pageLines - page.used;
      if (!lockedLabel && hasLocks) lockedLabel = `${ordinaryNumber}${pageSuffix(suffixNumber++)}`;
      if (lockedLabel) {
        const explicitNumber = Number(lockedLabel.match(/^\d+/)?.[0]);
        if (Number.isFinite(explicitNumber) && explicitNumber !== ordinaryNumber) {
          ordinaryNumber = explicitNumber;
          suffixNumber = 0;
        }
      } else ordinaryNumber += 1;
      page = { number: lockedLabel || String(ordinaryNumber), used: 0, entries: [] };
      pages.push(page);
      if (at.index !== undefined) breaks.push({ offset: 0, more: false, contd: '', ...at, fill, number: page.number });
    };
    const add = (entry, space = 0) => {
      page.entries.push({ ...entry, line: page.used + 1 });
      page.used += entry.lines.length + space;
    };
    const dualSide = (start, role) => {
      const side = [];
      for (let index = start; index < speechEnd(start); index += 1) {
        const [type, rawText, style] = blocks[index];
        const printed = slate.productionPrintText ? slate.productionPrintText(index) : rawText;
        const settings = blockSettings(index);
        grouped.add(index);
        if (printed != null) side.push({ index, type, settings, style, revision: slate.productionRevisionColor?.(index), lines: wrapWords(type === 'Character' ? printed.toUpperCase() : printed, settings.width) });
      }
      return side;
    };
    const sideLines = (side) => side.reduce((total, entry) => total + entry.lines.length + entry.settings.space, 0);
    blocks.forEach(([type, rawText, style, id, metadata = {}], index) => {
      if (grouped.has(index)) {
        pageByBlock[index] = page.number;
        return;
      }
      if (type === 'Character' && dualRole(index) === 'left') {
        const left = dualSide(index, 'left');
        const right = dualSide(speechEnd(index), 'right');
        const [leftLines, rightLines] = [sideLines(left), sideLines(right)];
        if (page.entries.length && Math.max(leftLines, rightLines) > pageLines - page.used) addPage(undefined, { index });
        const top = page.used;
        for (const entry of left) add(entry, entry.settings.space);
        page.used = top;
        for (const entry of right) add(entry, entry.settings.space);
        page.used = top + Math.max(leftLines, rightLines);
        duals.push({ start: speechEnd(index), end: speechEnd(speechEnd(index)) - 1, leftLines, rightLines });
        pageByBlock[index] = page.number;
        leadingCue = undefined;
        return;
      }
      if (metadata.pageBreak) {
        if (page.entries.length) addPage(undefined, { index });
        pageByBlock[index] = page.number;
        return;
      }
      const printed = slate.productionPrintText ? slate.productionPrintText(index) : rawText;
      if (printed == null || (type === 'Outline Action' && !includeOutline)) {
        pageByBlock[index] = page.number;
        return;
      }
      const settings = blockSettings(index);
      const upper = ['Scene Heading', 'Character', 'Transition', 'Shot'].includes(type) || settings.uppercase ? printed.toUpperCase() : printed;
      const display = autoContd(index) ? `${upper} (CONT'D)` : upper;
      const shown = display.replace(/\t/g, '    ');
      const rows = wrapRows(shown, settings.width);
      const splittable = shown.length === rawText.length;
      let taken = 0;
      let lines = rows.map((row) => row.text);
      const lockedLabel = locks[id];
      if (lockedLabel && lockedLabel !== page.number) {
        if (page.entries.length) addPage(lockedLabel, { index });
        else page.number = lockedLabel;
      }
      const nextType = blocks[index + 1]?.[0];
      const keepsNext = type === 'Scene Heading' || (type === 'Character' && ['Dialogue', 'Parenthetical'].includes(nextType)) || (type === 'Parenthetical' && nextType === 'Dialogue');
      const minimum = Math.min(lines.length, pageLines) + settings.space + (keepsNext ? 2 : 0);
      const previousType = page.entries.at(-1)?.type;
      const followsLead = ['Scene Heading', 'Character', 'Parenthetical'].includes(previousType);
      const room = pageLines - page.used;
      if (page.entries.length && minimum > room && (!followsLead || room < 2)) addPage(undefined, { index });
      pageByBlock[index] = page.number;
      const number = type === 'Scene Heading' ? (slate.productionSceneLabel ? slate.productionSceneLabel(index) : metadata.sceneNumber) : '';
      const entry = { index, type, settings, style, number, revision: slate.productionRevisionColor?.(index) };
      if (type === 'Character') leadingCue = upper.replace(/\s*\(CONT'?D\.?\)\s*$/i, '');
      while (lines.length > pageLines - page.used) {
        const isSpeech = type === 'Dialogue' && Boolean(leadingCue);
        const withheld = isSpeech ? 1 : 0;
        const fit = pageLines - page.used - withheld;
        if (fit > 0) {
          add({ ...entry, lines: lines.splice(0, fit) });
          taken += fit;
        }
        const more = isSpeech && fit > 0;
        if (more) add({ type: 'Character', settings: screenplaySettings('Character'), lines: ['(MORE)'] });
        addPage(undefined, { index, offset: splittable ? rows[taken].start : 0, more, contd: isSpeech ? `${leadingCue} (CONT'D)` : '' });
        if (isSpeech) add({ type: 'Character', settings: screenplaySettings('Character'), lines: wrapWords(`${leadingCue} (CONT'D)`, 34) });
      }
      if (lines.length) add({ ...entry, lines }, settings.space);
    });
    return { pages, pageByBlock, breaks, duals };
  }

  function makeTitlePage(project) {
    const page = make('section');
    page.className = 'slate-print-page slate-title-page';
    const center = make('div');
    center.className = 'slate-title-center';
    const title = make('div', project.title.toUpperCase());
    title.className = 'slate-cover-title';
    center.append(title);
    const info = project.titlePage || {};
    if (info.credit || info.author) {
      center.append(make('p', info.credit || 'Written by'), make('p', info.author || ''));
    }
    if (info.source) center.append(make('p', info.source));
    page.append(center);
    if (info.contact || info.draftDate) {
      const details = make('div', [info.contact, info.draftDate].filter(Boolean).join('\n'));
      details.className = 'slate-title-details';
      page.append(details);
    }
    return page;
  }

  function makePrintDocument({ includeTitle = Boolean(slate.state.titlePage), includeOutline = false, color = false } = {}) {
    const documentRoot = make('div');
    documentRoot.className = 'slate-print-document';
    const { pages } = paginate({ includeOutline });
    if (includeTitle) documentRoot.append(makeTitlePage(slate.state));
    for (const page of pages) {
      const paper = make('section');
      paper.className = 'slate-print-page';
      const number = make('span', `${page.number}.`);
      number.className = 'slate-print-number';
      paper.append(number);
      for (const entry of page.entries) {
        const line = make('div', entry.lines.join('\n'));
        line.className = 'slate-print-line';
        const { indent, width, align } = entry.settings;
        line.style.translate = `${indent}ch 0`;
        line.style.top = `calc(1in + ${((entry.line || 1) - 1) * 12}pt)`;
        line.style.width = `${width}ch`;
        line.style.textAlign = align || 'left';
        line.style.fontWeight = entry.style?.bold ? 'bold' : 'normal';
        line.style.fontStyle = entry.style?.italic ? 'italic' : 'normal';
        line.style.textDecoration = entry.style?.underline ? 'underline' : 'none';
        if (color && entry.revision && /^#[a-f0-9]{3,8}$/i.test(entry.revision)) line.style.color = entry.revision;
        if (entry.number) {
          const cue = make('span', entry.number);
          cue.className = 'slate-print-scene-label';
          line.prepend(cue);
        }
        if (entry.revision) {
          const mark = make('span', '*');
          mark.className = 'slate-print-revision-mark';
          mark.style.left = `${61 - indent}ch`;
          line.prepend(mark);
        }
        paper.append(line);
      }
      documentRoot.append(paper);
    }
    return documentRoot;
  }

  const printableStyles = `.slate-print-document{color:#181818;font:12pt/12pt 'Courier Prime','Courier New',monospace;background:#e7e8ea}.slate-print-page{position:relative;box-sizing:border-box;width:${letterInches}in;height:11in;margin:16px auto;padding:1in 1in 1in 1.5in;background:white;overflow:hidden}.slate-print-number{position:absolute;top:.53in;right:1in}.slate-print-line{position:absolute;left:1.5in;white-space:pre;margin:0}.slate-print-scene-label,.slate-print-revision-mark{position:absolute;left:-5ch}.slate-title-center{position:absolute;text-align:center;left:1in;right:1in;top:3.45in;white-space:pre-wrap}.slate-cover-title{text-decoration:underline;font-weight:bold;margin-bottom:28pt}.slate-title-details{position:absolute;left:1.5in;bottom:1in;white-space:pre-wrap}@page{size:letter;margin:0}@media print{.slate-print-page{margin:0;break-after:page}.slate-print-page:last-child{break-after:auto}.slate-print-document{background:white}}`;

  function plainText() {
    const { pages } = paginate();
    return pages.map((page) => {
      const lines = [];
      for (const entry of page.entries) {
        const { indent, width, align } = entry.settings;
        entry.lines.forEach((line, offset) => {
          const row = entry.line - 1 + offset;
          while (lines.length <= row) lines.push('');
          const extra = Math.max(0, width - Array.from(line).length);
          const padding = align === 'right' ? extra : align === 'center' ? Math.floor(extra / 2) : 0;
          lines[row] = lines[row].padEnd(indent + padding) + line;
        });
      }
      return lines.join('\n');
    }).join('\n\n');
  }

  function rtfText(value) {
    return value.replace(/[\\{}\r\n\u007f-\uffff]/g, (character) => {
      if (character === '\n') return '\\line ';
      if ('\\{}'.includes(character)) return '\\' + character;
      const code = character.charCodeAt(0);
      return character === '\r' ? '' : `\\u${code > 32767 ? code - 65536 : code}?`;
    });
  }

  function formatRtf() {
    const groups = paginate().pages.map((page) => {
      let end = 1;
      const paragraphs = [`\\pard\\qr ${rtfText(page.number)}.\\par`];
      for (const entry of page.entries) {
        for (; end < entry.line; end += 1) paragraphs.push('\\pard\\par');
        end += entry.lines.length;
        const { indent, width, align } = entry.settings;
        const margin = 60 - indent - width;
        const style = `${entry.style?.bold ? '\\b' : '\\b0'}${entry.style?.italic ? '\\i' : '\\i0'}${entry.style?.underline ? '\\ul' : '\\ul0'}`;
        paragraphs.push(`\\pard\\${align === 'right' ? 'qr' : align === 'center' ? 'qc' : 'ql'}\\li${indent * 144}\\ri${margin * 144}${style} ${rtfText(entry.lines.join('\n'))}\\par`);
      }
      return paragraphs.join('\n');
    });
    return `{\\rtf1\\ansi\\deff0\\uc1{\\fonttbl{\\f0 Courier New;}}\\paperw12240\\paperh15840\\margl2160\\margr1440\\margt1080\\margb1440\\fs24\\sl240\\slmult0\n${groups.join('\\page\n')}}`;
  }

  function formatHtml(options) {
    return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${escapeMarkup(slate.state.title)}</title><style>body{margin:0}${printableStyles}</style></head><body>${makePrintDocument(options).outerHTML}</body></html>`;
  }

  function exportFile(format) {
    const output = {
      fdx: [() => formatFdx(slate.state), 'application/xml'],
      fountain: [() => formatFountain(slate.state), 'text/plain'],
      txt: [plainText, 'text/plain'],
      rtf: [formatRtf, 'application/rtf'],
      html: [() => formatHtml({ color: true }), 'text/html'],
      json: [() => JSON.stringify(slate.state, null, 2), 'application/json']
    }[format];
    if (!output) return;
    const [serialize, mime] = output;
    slate.download(`${extensions(slate.state.title)}.${format}`, serialize(), `${mime};charset=utf-8`);
  }

  function openExport() {
    const content = make('div');
    content.className = 'slate-format-options';
    for (const [format, label] of formats) {
      const button = make('button', label, { type: 'button' });
      button.onclick = () => {
        exportFile(format);
        dialog.close();
      };
      content.append(button);
    }
    const pdf = make('button', 'Print or save PDF', { type: 'button' });
    pdf.onclick = () => { dialog.close(); openPrintPreview(); };
    content.append(pdf);
    const dialog = slate.dialog('Export screenplay', content);
  }

  function formField(form, label, value, multiline = false) {
    const container = make('label', label);
    const input = make(multiline ? 'textarea' : 'input', undefined, { value });
    container.append(input);
    form.append(container);
    return input;
  }

  function openTitlePage() {
    const content = make('form');
    content.className = 'slate-format-form';
    const title = formField(content, 'Screenplay title', slate.state.title);
    title.required = true;
    const details = slate.state.titlePage || {};
    const fields = Object.fromEntries(metadataFields.map(([name, label, defaultValue]) => [name, formField(content, label, details[name] ?? defaultValue, ['source', 'contact'].includes(name))]));
    const actions = make('div');
    actions.className = 'slate-format-buttons';
    const save = make('button', 'Save title page', { type: 'submit' });
    save.className = 'primary';
    actions.append(save);
    if (slate.state.titlePage) {
      const remove = make('button', 'Remove title page', { type: 'button' });
      remove.onclick = () => {
        slate.commit((project) => { delete project.titlePage; });
        dialog.close();
      };
      actions.append(remove);
    }
    content.append(actions);
    const dialog = slate.dialog('Title page', content);
    content.onsubmit = (event) => {
      event.preventDefault();
      if (!title.value.trim()) return;
      slate.commit((project) => {
        project.title = title.value.trim();
        project.titlePage = Object.fromEntries(Object.entries(fields).map(([key, input]) => [key, input.value.trim()]));
      });
      dialog.close();
      slate.toast('Title page saved');
    };
  }

  function addToggle(container, label, checked, onToggle) {
    const wrapper = make('label');
    const checkbox = make('input', undefined, { type: 'checkbox', checked });
    checkbox.onchange = () => onToggle(checkbox.checked);
    wrapper.append(checkbox, document.createTextNode(label));
    container.append(wrapper);
  }

  function printScreenplay(options) {
    const printed = makePrintDocument(options);
    printed.classList.add('slate-print-output');
    document.body.append(printed);
    window.addEventListener('afterprint', () => printed.remove(), { once: true });
    window.print();
    printed.remove();
  }

  function openPrintPreview() {
    const content = make('div');
    content.className = 'slate-preview-content';
    const controls = make('div');
    controls.className = 'slate-preview-controls';
    const preview = make('div');
    preview.className = 'slate-preview-scroll';
    const stats = make('span');
    stats.className = 'slate-preview-stats';
    const options = { includeTitle: Boolean(slate.state.titlePage), includeOutline: false, color: false };
    const refresh = () => {
      const printDocument = makePrintDocument(options);
      preview.replaceChildren(printDocument);
      const count = printDocument.children.length;
      stats.textContent = `${count} ${count === 1 ? 'page' : 'pages'}`;
    };
    for (const [name, label] of [['includeTitle', 'Title page'], ['includeOutline', 'Outline'], ['color', 'Revision colors']]) {
      addToggle(controls, label, options[name], (enabled) => {
        options[name] = enabled;
        refresh();
      });
    }
    const button = make('button', 'Print or save PDF', { type: 'button' });
    button.className = 'primary';
    button.onclick = () => printScreenplay(options);
    controls.append(stats, button);
    content.append(controls, preview);
    const dialog = slate.dialog('Print preview', content);
    dialog.classList.add('slate-preview-dialog');
    refresh();
  }

  const templates = [
    { title: 'Screenplay', description: 'Feature film or short film', blocks: [['Scene Heading', 'INT. LOCATION - DAY'], ['Action', '']] },
    { title: 'Teleplay', description: 'Episodic television with act breaks', blocks: [['General', 'TEASER'], ['Scene Heading', 'INT. LOCATION - DAY'], ['Action', ''], ['General', 'END OF TEASER'], ['General', 'ACT ONE']] },
    { title: 'Stage play', description: 'Acts, scenes, and stage directions', blocks: [['General', 'ACT I'], ['General', 'Scene 1'], ['Action', ''], ['Character', 'CHARACTER'], ['Dialogue', '']] },
    { title: 'Comic script', description: 'A page and panel structure', blocks: [['General', 'PAGE ONE'], ['General', 'PANEL 1'], ['Action', ''], ['Character', 'CHARACTER'], ['Dialogue', '']] },
    { title: 'Blank', description: 'A single empty paragraph', blocks: [['Action', '']] }
  ];

  function openTemplates() {
    const content = make('div');
    content.className = 'slate-format-options slate-template-options';
    for (const template of templates) {
      const button = make('button', undefined, { type: 'button' });
      button.append(make('strong', template.title), make('span', template.description));
      button.onclick = () => {
        if (window.confirm('Open a new draft? You can return to the current draft with Undo or save a backup first.') === false) return;
        const project = emptyProject(`Untitled ${template.title === 'Blank' ? 'Script' : template.title}`);
        project.template = template.title;
        project.blocks = structuredClone(template.blocks);
        (slate.newProject || slate.replace)(project);
        dialog.close();
        slate.goto(0);
      };
      content.append(button);
    }
    const dialog = slate.dialog('New from template', content);
  }

  const printStyle = make('style', printableStyles);
  document.head.append(printStyle);
  const input = select('#file');
  input.accept = '.fdx,.fountain,.spmd,.txt,.pdf,.json';
  let importSequence = 0;
  input.onchange = async () => {
    const file = input.files[0];
    input.value = '';
    if (!file) return;
    const sequence = ++importSequence;
    try {
      if (file.name.toLowerCase().endsWith('.pdf')) slate.toast('Reading text from PDF…');
      const imported = await importFile(file);
      if (sequence !== importSequence) return;
      if (!imported.blocks.length) throw new Error('The file contains no screenplay paragraphs.');
      if (!window.confirm(`Open “${imported.title}” in Slate?`)) return;
      (slate.newProject || slate.replace)(imported);
      slate.goto(0);
      slate.toast('Screenplay imported');
    } catch (error) {
      if (sequence === importSequence) slate.toast(`Import failed: ${error.message}`);
    }
  };
  const openImport = () => input.click();
  if (select('#import')) select('#import').onclick = openImport;
  if (select('#export')) select('#export').onclick = openExport;
  if (select('#print')) select('#print').onclick = openPrintPreview;
  for (const [name, command] of Object.entries({ 'title-page': openTitlePage, 'print-preview': openPrintPreview, export: openExport, import: openImport, templates: openTemplates })) {
    slate.register(name, command);
  }
  slate.formats = { parseFdx, parseFountain, formatFdx, formatFountain, paginate, emptyProject, blockSettings, autoContd, plainText, pageLines };
  slate.pageOf = (index) => paginate().pageByBlock[index] || '1';
  slate.pagesForBlocks = () => paginate().pageByBlock;
  slate.pageAnchors = () => {
    const { pages, pageByBlock } = paginate();
    return Object.fromEntries(pages.flatMap((page) => {
      const first = page.entries.find(({ index }) => index !== undefined && pageByBlock[index] === page.number);
      return first ? [[slate.paragraphId(first.index), page.number]] : [];
    }));
  };
})();
