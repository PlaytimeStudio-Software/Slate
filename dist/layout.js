(() => {
  const S = window.Slate;
  const { paginate, blockSettings, autoContd, pageLines } = S.formats;
  const editor = document.querySelector('#editor');
  let result;
  let pending;
  let lengths = '';
  let lifted = [];

  function pagination() {
    result ??= paginate();
    return result;
  }

  function sceneLines(scene) {
    let lines = 0;
    for (const page of pagination().pages) {
      for (const entry of page.entries) {
        if (entry.index >= scene.index && entry.index < scene.end) lines += entry.lines.length + entry.settings.space;
      }
    }
    return lines;
  }

  function sceneLength(scene) {
    const eighths = Math.max(1, Math.round(sceneLines(scene) / pageLines * 8));
    const whole = Math.floor(eighths / 8);
    const part = eighths % 8 ? eighths % 8 + '/8' : '';
    return ' · ' + [whole || '', part].filter(Boolean).join(' ') + ' pg';
  }

  function layoutDecorate(paragraph, index) {
    const [, , , , metadata = {}] = S.state.blocks[index];
    const settings = blockSettings(index);
    paragraph.style.setProperty('--indent', settings.indent);
    paragraph.style.setProperty('--width', settings.width);
    paragraph.style.setProperty('--space', settings.space);
    paragraph.style.marginLeft = '';
    paragraph.style.textAlign = settings.align ?? '';
    paragraph.classList.toggle('forced-break', Boolean(metadata.pageBreak));
  }

  function clearBreaks(paragraph) {
    if (!paragraph.dataset.breaks) return;
    paragraph.querySelectorAll('.page-split').forEach(split => split.remove());
    paragraph.normalize();
    delete paragraph.dataset.breaks;
  }

  function piece(className) {
    const element = document.createElement('i');
    element.className = className;
    return element;
  }

  // The pieces carry their labels in attributes so the paragraph's text stays exactly what the writer typed.
  function insertBreak(paragraph, item) {
    const split = document.createElement('span');
    split.className = 'page-split';
    split.contentEditable = 'false';
    split.style.setProperty('--fill', item.fill);
    const head = piece('page-head');
    head.dataset.number = item.number;
    if (item.more) split.append(piece('page-more'));
    split.append(piece('page-fill'), piece('page-foot'), piece('page-gap'), head);
    if (item.contd) {
      const cue = piece('page-contd');
      cue.dataset.text = item.contd;
      split.append(cue);
    }
    if (!item.offset || !paragraph.textContent) {
      paragraph.prepend(split);
      return;
    }
    const [node, at] = textPosition(paragraph, item.offset);
    node.parentNode.insertBefore(split, node.splitText(at));
  }

  function paginateEditor() {
    cancelAnimationFrame(pending);
    result = paginate();
    const byBlock = new Map();
    if (!document.body.classList.contains('compact-script')) {
      for (const item of result.breaks) byBlock.set(item.index, [...(byBlock.get(item.index) ?? []), item]);
    }
    [...editor.children].forEach((paragraph, index) => {
      const wanted = byBlock.get(index) ?? [];
      const signature = wanted.length ? JSON.stringify(wanted) : '';
      if ((paragraph.dataset.breaks ?? '') === signature) return;
      clearBreaks(paragraph);
      for (const item of wanted.toSorted((left, right) => right.offset - left.offset)) insertBreak(paragraph, item);
      if (signature) paragraph.dataset.breaks = signature;
    });
    for (const paragraph of lifted) {
      paragraph.style.removeProperty('--lift');
      if (paragraph.isConnected) layoutDecorate(paragraph, Number(paragraph.dataset.index));
    }
    lifted = [];
    for (const { start, end, leftLines, rightLines } of byBlock.size || result.pages.length === 1 ? result.duals : []) {
      const [first, last] = [editor.children[start], editor.children[end]];
      first.style.setProperty('--lift', leftLines);
      last.style.setProperty('--space', blockSettings(end).space + Math.max(0, leftLines - rightLines));
      lifted.push(first, last);
    }
    [...editor.children].forEach((paragraph, index) => {
      if (S.state.blocks[index][0] === 'Character') paragraph.toggleAttribute('data-contd', autoContd(index));
    });
    editor.style.setProperty('--tail', byBlock.size || result.pages.length === 1 ? Math.max(0, pageLines - result.pages.at(-1).used) : 0);
    const next = S.scenes().map(sceneLines).join();
    if (next !== lengths) {
      lengths = next;
      S.renderScenes();
    }
    S.onPaginate?.();
  }

  Object.assign(S, {
    layoutDecorate, clearBreaks, paginateEditor, pagination, sceneLength,
    paginateSoon() {
      cancelAnimationFrame(pending);
      pending = requestAnimationFrame(paginateEditor);
    }
  });

  [...editor.children].forEach(layoutDecorate);
  paginateEditor();
})();
