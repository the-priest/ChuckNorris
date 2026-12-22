(() => {
  // what a person can click or type into, numbered; kept for the next actions
  const SEL = 'a[href],button,input:not([type=hidden]),select,textarea,summary,[role=button],[role=link],[role=checkbox],' +
    '[role=radio],[role=tab],[role=menuitem],[role=option],[role=switch],[role=combobox],[role=textbox],[role=searchbox],' +
    '[contenteditable=""],[contenteditable=true],[onclick]';
  const tidy = t => (t || '').replace(/\s+/g, ' ').trim();
  const seen = e => {
    if (e.type === 'file') return true;
    const r = e.getBoundingClientRect(), s = e.ownerDocument.defaultView.getComputedStyle(e);
    return r.width > 1 && r.height > 1 && s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0.05;
  };
  const every = () => {
    const out = [];
    const walk = root => {
      for (const e of root.querySelectorAll('*')) {
        if (e.matches(SEL) && seen(e)) out.push(e);
        if (e.shadowRoot) walk(e.shadowRoot);
        if (e.tagName === 'IFRAME') { try { if (e.contentDocument) walk(e.contentDocument); } catch (_) { /* another site's */ } }
      }
    };
    walk(document);
    return out;
  };
  const name = e => tidy(e.getAttribute('aria-label') || (e.labels && e.labels[0] && e.labels[0].innerText) || e.placeholder ||
    (/^(INPUT|SELECT|TEXTAREA)$/.test(e.tagName) ? (/^(submit|button|reset)$/.test(e.type) ? e.value : e.name || e.id) : e.innerText) ||
    e.title || (e.querySelector && e.querySelector('img[alt]') || {}).alt || e.id || '').slice(0, 90);
  const kind = e => {
    const t = e.tagName.toLowerCase(), r = e.getAttribute('role');
    return t === 'a' ? 'link' : t === 'input' ? (/^(submit|button|reset|image)$/.test(e.type) ? 'button' : e.type === 'text' ? 'field' : e.type)
      : t === 'textarea' ? 'field' : t === 'select' ? 'choice' : t === 'summary' ? 'button' : r || (e.isContentEditable ? 'field' : t === 'button' ? t : 'clickable');
  };
  const line = (e, i) => {
    let s = `[${i + 1}] ${kind(e)} "${name(e)}"`;
    if (/^(INPUT|TEXTAREA)$/.test(e.tagName) && !/^(submit|button|reset|image|file|checkbox|radio)$/.test(e.type) && e.value)
      s += e.type === 'password' ? ' = (filled)' : ` = "${tidy(e.value).slice(0, 60)}"`;
    if (e.tagName === 'SELECT') s += ` = "${tidy((e.selectedOptions[0] || {}).text)}" of ${[...e.options].slice(0, 12).map(o => tidy(o.text)).join(' | ')}${e.options.length > 12 ? ' | …' : ''}`;
    if (e.checked || e.getAttribute('aria-checked') === 'true' || e.getAttribute('aria-selected') === 'true') s += ' (on)';
    if (e.disabled || e.getAttribute('aria-disabled') === 'true') s += ' (disabled)';
    if (e.tagName === 'A') { const h = e.getAttribute('href') || ''; if (h.length > 1 && h.length < 70 && !h.startsWith('javascript:')) s += ` → ${h}`; }
    return s;
  };
  const find = t => {
    const n = /^\[?(\d+)\]?$/.exec(t);
    if (n) {
      const e = (window.__chuck || [])[n[1] - 1];
      if (!e) throw `there is no [${n[1]}] on the page as you last saw it`;
      if (!e.isConnected) throw `[${n[1]}] is gone: the page changed since you saw it (look again)`;
      return e;
    }
    if (!/^text=/.test(t)) { try { const e = document.querySelector(t); if (e) return e; } catch (_) { /* words, not a selector */ } }
    const w = tidy(t.replace(/^text=/, '').replace(/^["']|["']$/g, '')).toLowerCase(), all = every();
    const at = e => [name(e), tidy(e.innerText), tidy(e.value)].map(x => x.toLowerCase());
    return all.find(e => at(e).includes(w)) || all.filter(e => at(e).some(x => x.includes(w))).sort((a, b) => tidy(a.innerText).length - tidy(b.innerText).length)[0]
      || (() => { throw `nothing here matches \`${t}\``; })();
  };
  const place = e => {
    e.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' });
    const r = e.getBoundingClientRect();
    let x = r.left + r.width / 2, y = r.top + r.height / 2, w = e.ownerDocument.defaultView;
    const top = e.getRootNode().elementFromPoint && e.getRootNode().elementFromPoint(x, y);
    while (w !== window && w.frameElement) { const f = w.frameElement.getBoundingClientRect(); x += f.left; y += f.top; w = w.parent; }
    return [x, y, !top || top === e || e.contains(top) || top.contains(e) || (e.labels && [...e.labels].some(l => l.contains(top)))];
  };
  const set = (e, v) => {
    const p = e.tagName === 'SELECT' ? HTMLSelectElement : e.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(p.prototype, 'value').set.call(e, v);
    for (const n of ['input', 'change']) e.dispatchEvent(new Event(n, { bubbles: true }));
  };
  return {
    list(max) { const l = window.__chuck = every(); return { n: l.length, lines: l.slice(0, max).map(line) }; },
    // where it is once the page has settled after scrolling to it, and a watch for the click reaching it
    async place(t) {
      const e = find(t);
      place(e);
      await new Promise(r => { requestAnimationFrame(() => requestAnimationFrame(r)); setTimeout(r, 250); });
      window.__chuck_hit = false;
      e.addEventListener('pointerdown', () => { window.__chuck_hit = true; }, { once: true, capture: true });
      return place(e);
    },
    missed(t) { if (window.__chuck_hit === false) { const e = find(t); if (e.isConnected) e.click(); } },
    press(t) { find(t).click(); },
    // true: typed in by the browser next; false: set already (a date, a slider)
    ready(t, v, key) {
      const e = find(t);
      if (e.disabled || e.readOnly) throw `\`${t}\` can't be changed (it is ${e.disabled ? 'disabled' : 'read-only'})`;
      if (e.tagName === 'SELECT') throw `\`${t}\` is a choice: use \`select ${t} <option>\``;
      if (/^(date|time|month|week|datetime-local|color|range)$/.test(e.type)) { const old = e.value; set(e, v); if (e.value !== v && set(e, old) === undefined) throw `\`${v}\` isn't a value for a ${e.type} field`; return false; }
      if (!('value' in e) && !e.isContentEditable) throw `\`${t}\` isn't a field`;
      place(e); e.focus();
      if (key) e.style.webkitTextSecurity = 'disc'; // a key isn't for whoever looks at the page
      if (e.select) e.select(); else e.ownerDocument.getSelection().selectAllChildren(e);
      return true;
    },
    select(t, v) {
      const e = find(t), w = tidy(v).toLowerCase();
      if (e.tagName !== 'SELECT') throw `\`${t}\` isn't a drop-down list: click it, then click the option`;
      const o = [...e.options].find(o => tidy(o.text).toLowerCase() === w || o.value === v) || [...e.options].find(o => tidy(o.text).toLowerCase().includes(w));
      if (!o) throw `no option \`${v}\`; there are: ${[...e.options].slice(0, 30).map(o => tidy(o.text)).join(' | ')}`;
      set(e, o.value); return tidy(o.text);
    },
    file(t) { const e = find(t); const f = e.type === 'file' ? e : e.querySelector('input[type=file]') || (e.control && e.control.type === 'file' && e.control); if (!f) throw `\`${t}\` doesn't take files`; return f; },
  };
})()
