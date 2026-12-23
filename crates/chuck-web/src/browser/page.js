(() => {
  // what a person can click or type into, numbered; kept for the next actions
  const SEL = 'a[href],button,input:not([type=hidden]),select,textarea,summary,[role=button],[role=link],[role=checkbox],' +
    '[role=radio],[role=tab],[role=menuitem],[role=option],[role=switch],[role=combobox],[role=textbox],[role=searchbox],' +
    '[contenteditable=""],[contenteditable=true],[onclick]';
  const tidy = t => (t || '').replace(/\s+/g, ' ').trim();
  const style = e => e.ownerDocument.defaultView.getComputedStyle(e);
  const drawn = e => {
    const r = e.getBoundingClientRect(), s = style(e);
    return r.width > 1 && r.height > 1 && s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0.05;
  };
  const tickable = e => e.tagName === 'INPUT' && /^(checkbox|radio)$/.test(e.type);
  // what of it is on the screen: a tick box the page draws itself is its label
  const body = e => (tickable(e) && !drawn(e) && e.labels && [...e.labels].find(drawn)) || e;
  const seen = e => e.type === 'file' || drawn(body(e));
  // a hand appears over it, and it isn't only the inside of what is clickable already
  const hand = e => !e.closest('label') && style(e).cursor === 'pointer' && !(e.parentElement && style(e.parentElement).cursor === 'pointer') && !e.closest(SEL);
  // every document in the page: frames of the same site, and what components keep to themselves
  const roots = (root = document, out = []) => {
    out.push(root);
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) roots(e.shadowRoot, out);
      if (e.tagName === 'IFRAME') { try { if (e.contentDocument) roots(e.contentDocument, out); } catch (_) { /* another site's */ } }
    }
    return out;
  };
  const every = () => {
    const out = [];
    const walk = root => {
      for (const e of root.querySelectorAll('*')) {
        if ((e.matches(SEL) || hand(e)) && seen(e)) out.push(e);
        if (e.shadowRoot) walk(e.shadowRoot);
        if (e.tagName === 'IFRAME') { try { if (e.contentDocument) walk(e.contentDocument); } catch (_) { /* another site's */ } }
      }
    };
    walk(document);
    return out;
  };
  const isField = e => /^(INPUT|SELECT|TEXTAREA)$/.test(e.tagName);
  // a field without a label of its own: the words before it (after it, for a tick box)
  const beside = e => {
    const way = tickable(e) ? 'nextSibling' : 'previousSibling';
    for (let p = e, i = 0; p && i < 3 && !/^(FORM|BODY|LABEL)$/.test(p.tagName); p = p.parentElement, i++) {
      let s = p[way];
      while (s && (s.nodeType === 8 || !tidy(s.textContent))) s = s[way];
      if (s) { const t = tidy(s.textContent); return t.length < 60 && /\p{L}{2}/u.test(t) && !(s.querySelector && s.querySelector('input,select,textarea,script')) ? t : ''; }
    }
    return '';
  };
  const name = e => tidy(e.getAttribute('aria-label') ||
    (e.getAttribute('aria-labelledby') || '').split(/\s+/).map(i => i && (e.getRootNode().getElementById(i) || {}).innerText || '').join(' ').trim() ||
    (e.labels && e.labels[0] && e.labels[0].innerText) || e.placeholder ||
    (isField(e) ? (/^(submit|button|reset)$/.test(e.type) ? e.value || e.type : e.title || beside(e) || e.name || e.id) : e.innerText) ||
    e.title || (e.querySelector && (e.querySelector('img[alt]') || {}).alt || (e.querySelector('svg title') || {}).textContent) || e.id || '').slice(0, 90);
  const kind = e => {
    const t = e.tagName.toLowerCase(), r = e.getAttribute('role');
    return t === 'a' ? 'link' : t === 'input' ? (/^(submit|button|reset|image)$/.test(e.type) ? 'button' : e.type === 'text' ? 'field' : e.type)
      : t === 'textarea' ? 'field' : t === 'select' ? 'choice' : t === 'summary' ? 'button' : r || (e.isContentEditable ? 'field' : t === 'button' ? t : 'clickable');
  };
  const on = e => e.checked || ['aria-checked', 'aria-selected', 'aria-pressed'].some(a => e.getAttribute(a) === 'true');
  const off = e => e.disabled || e.getAttribute('aria-disabled') === 'true';
  const wrong = e => { try { return e.matches(':user-invalid') ? e.validationMessage || 'not accepted' : e.getAttribute('aria-invalid') === 'true' ? 'not accepted' : ''; } catch (_) { return ''; } };
  const line = (e, i) => {
    let s = `[${i}] ${kind(e)} "${name(e)}"`;
    const text = /^(INPUT|TEXTAREA)$/.test(e.tagName) && !/^(submit|button|reset|image|file|checkbox|radio)$/.test(e.type);
    if (text && e.value) s += e.type === 'password' ? ' = (filled)' : ` = "${tidy(e.value).slice(0, 60)}"`;
    if (e.isContentEditable && e.getAttribute('aria-label') && tidy(e.innerText)) s += ` = "${tidy(e.innerText).slice(0, 60)}"`;
    if (e.type === 'file' && e.files.length) s += ` = ${[...e.files].map(f => f.name).join(', ').slice(0, 80)}`;
    if (e.tagName === 'SELECT') s += ` = "${tidy((e.selectedOptions[0] || {}).text)}" of ${[...e.options].slice(0, 12).map(o => tidy(o.text)).join(' | ')}${e.options.length > 12 ? ' | …' : ''}`;
    if (on(e)) s += ' (on)';
    if (e.getAttribute('aria-expanded') === 'true') s += ' (open)';
    if (off(e)) s += ' (disabled)';
    else if (wrong(e)) s += ` (${wrong(e)})`;
    else if (e.required && !e.value) s += ' (required)';
    if (e.tagName === 'A') { const h = e.getAttribute('href') || ''; if (h.length > 1 && h.length < 70 && !h.startsWith('javascript:')) s += ` → ${h}`; }
    return s;
  };
  // where else the page leads: links in menus that are closed now
  const tucked = shown => {
    const have = new Set(shown.filter(e => e.tagName === 'A').map(e => e.href)), out = [];
    have.add(location.href);
    for (const a of document.querySelectorAll('a[href]')) {
      const t = tidy(a.textContent) || a.getAttribute('aria-label') || '', h = a.getAttribute('href');
      if (!t || !/^https?:|^file:/.test(a.href) || h.startsWith('#') || have.has(a.href) || seen(a)) continue;
      have.add(a.href);
      out.push(`"${t.slice(0, 50)}"${h.length < 60 ? ` → ${h}` : ''}`);
    }
    return out.length > 15 ? [...out.slice(0, 12), `… ${out.length - 12} more`] : out;
  };
  const words = t => tidy(t.replace(/^text=/, '').replace(/^["']|["']$/g, '')).toLowerCase();
  // the smallest thing on the page that shows these words, clickable or not
  const inside = (e, w) => {
    for (const c of e.children) {
      if (!/^(SCRIPT|STYLE|TEMPLATE|NOSCRIPT)$/.test(c.tagName) && tidy(c.textContent).toLowerCase().includes(w)) { const r = inside(c, w); if (r) return r; }
    }
    return e.tagName && drawn(e) && tidy(e.innerText).toLowerCase().includes(w) ? e : null;
  };
  const shows = w => { for (const r of roots()) { const e = inside(r.body || r, w); if (e) return e; } return null; };
  // by selector, the one that is to be seen if there are several
  const chosen = t => {
    if (/^text=/.test(t)) return null;
    try {
      const quick = document.querySelector(t);
      if (quick && seen(quick)) return quick;
      const all = roots().flatMap(r => [...r.querySelectorAll(t)]);
      return all.find(seen) || all[0] || null;
    } catch (_) { return null; /* words, not a selector */ }
  };
  const find = t => {
    const n = /^\s*\[?(\d+)\]?\s*$/.exec(t);
    if (n) {
      const e = (window.__chuck || [])[n[1] - 1 - (window.__chuck_from || 0)];
      if (!e) throw `there is no [${n[1]}] on the page as you last saw it`;
      if (!e.isConnected) throw `[${n[1]}] is gone: the page changed since you saw it (look again)`;
      return e;
    }
    // "Search", "Details", "Address": the words on a button before the tag of that name
    const plain = /^[a-z]+$/i.test(t), c = !plain && chosen(t);
    if (c) return c;
    const w = words(t), all = w ? every() : [];
    const at = e => [name(e), tidy(body(e).innerText), tidy(e.value)].map(x => x.toLowerCase());
    const part = () => all.filter(e => at(e).some(x => x.includes(w))).sort((a, b) => tidy(a.innerText).length - tidy(b.innerText).length)[0];
    return all.find(e => at(e).includes(w)) || (plain && (/^[A-Z]/.test(t) ? part() || chosen(t) : chosen(t))) || part()
      || (w && [shows(w)].find(e => e && e.tagName !== 'BODY')) || (() => { throw `nothing here matches \`${t}\``; })();
  };
  const called = e => tidy(name(e) || e.getAttribute('class') || e.tagName.toLowerCase()).slice(0, 50);
  // a point of it that a click reaches, on the page; else its middle, and what lies over it there
  const spot = e => {
    const b = body(e), r = b.getBoundingClientRect(), root = b.getRootNode();
    const mids = [r, ...[...b.getClientRects()].slice(0, 3)].map(q => [q.left + q.width / 2, q.top + q.height / 2]);
    const all = [...mids, [r.left + r.width * 0.2, r.top + r.height / 2], [r.left + r.width * 0.8, r.top + r.height / 2], [r.left + r.width / 2, r.top + r.height * 0.8]];
    const top = p => root.elementFromPoint && root.elementFromPoint(...p);
    const free = p => { const t = top(p); return !t || t === b || b.contains(t) || t.contains(b) || t === e || (e.labels && [...e.labels].some(l => l.contains(t))); };
    const ok = drawn(b) && all.find(p => top(p) && free(p)), over = !ok && drawn(b) && top(all[0]);
    let [x, y] = ok || all[0], w = b.ownerDocument.defaultView;
    while (w !== window && w.frameElement) { const f = w.frameElement.getBoundingClientRect(); x += f.left + w.frameElement.clientLeft; y += f.top + w.frameElement.clientTop; w = w.parent; }
    return [x, y, !!ok || (drawn(b) && free(all[0])), !drawn(b) ? 'it isn\'t shown now' : over ? `"${called(over)}" lies over it` : ''];
  };
  const view = (e, block = 'center') => body(e).scrollIntoView({ block, inline: block, behavior: 'instant' });
  const settled = () => new Promise(r => { requestAnimationFrame(() => requestAnimationFrame(r)); setTimeout(r, 250); });
  const set = (e, v) => {
    const p = e.tagName === 'SELECT' ? HTMLSelectElement : e.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(p.prototype, 'value').set.call(e, v);
    for (const n of ['input', 'change']) e.dispatchEvent(new Event(n, { bubbles: true }));
  };
  const usable = (t, e) => { if (off(e)) throw `\`${t}\` is greyed out now: something has to be filled in, ticked or loaded first`; return e; };
  const aim = async (t, e) => {
    view(e);
    await settled();
    window.__chuck_hit = false;
    window.__chuck_last = e;
    body(e).addEventListener('pointerdown', () => { window.__chuck_hit = true; }, { once: true, capture: true });
    return spot(e);
  };
  return {
    // `from`: how many are numbered before these; `say`: the words on it too
    list(max, from, say) {
      const l = window.__chuck = every();
      window.__chuck_from = from || 0;
      return { n: l.length, lines: l.slice(0, max).map((e, i) => line(e, i + 1 + (from || 0))), hidden: from ? [] : tucked(l), text: say && document.body ? document.body.innerText.replace(/\s*\n\s*/g, '\n').slice(0, 900) : '' };
    },
    // is it there to see: words anywhere on the page, or a selector's
    there(t) {
      const w = words(t);
      if (!/^text=/.test(t)) { try { if (roots().some(r => [...r.querySelectorAll(t)].some(seen))) return true; } catch (_) { /* words */ } }
      return !!w && (!!shows(w) || every().some(e => [name(e), tidy(e.value)].some(x => x.toLowerCase().includes(w))));
    },
    show(t) { const n = /^\[?\d+\]?$/.test(t), e = n ? find(t) : chosen(t) || shows(words(t)); if (!e) throw `nothing here shows \`${t}\``; view(e, 'start'); },
    // where it is once the page has settled after scrolling to it, and a watch for the click reaching it
    async place(t, act) { const e = find(t); if (act) usable(t, e); return aim(t, e); },
    // a link in a closed menu
    async link(t) {
      const w = words(t), all = [...document.querySelectorAll('a[href]')].map(a => [a, tidy(a.textContent || a.getAttribute('aria-label')).toLowerCase()]);
      const e = (all.find(x => x[1] === w) || all.find(x => w && x[1].includes(w)) || [])[0];
      if (!e) throw `nothing here matches \`${t}\``;
      e.click(); return tidy(e.textContent).slice(0, 60);
    },
    // both ends of a drag, both in view if they fit
    async both(a, b) {
      const [x, y] = [find(a), find(b)];
      view(x, 'nearest'); view(y, 'nearest');
      await settled();
      return [spot(x), spot(y), innerWidth, innerHeight];
    },
    spot(t) { return spot(find(t)); },
    press() { const e = window.__chuck_last; window.__chuck_hit = true; if (e && e.isConnected) e.click(); },
    // after a click: pressed again if it never got there; and why a form didn't go off
    missed() {
      const e = window.__chuck_last;
      if (!e || !e.isConnected) return '';
      if (window.__chuck_hit === false) e.click();
      const f = e.form;
      if (!f || !/^(submit|image)$/.test(e.type) || f.noValidate || e.formNoValidate) return '';
      const bad = [...f.elements].filter(x => x.willValidate && !x.validity.valid);
      return bad.slice(0, 5).map(x => `"${name(x)}": ${x.validationMessage}`).join('; ');
    },
    // a tick box or switch: does it have to be clicked to be so?
    async tick(t, want) {
      let e = find(t);
      if (!('checked' in e) && !e.hasAttribute('aria-checked') && !e.hasAttribute('aria-pressed')) e = e.querySelector('input[type=checkbox],input[type=radio],[role=switch],[role=checkbox]') || (e.control && tickable(e.control) ? e.control : null);
      if (!e) throw `\`${t}\` isn't something to tick: click it`;
      if (!!on(e) === want) return null;
      if (e.type === 'radio' && !want) throw `\`${t}\` is one of several: tick another of them instead`;
      return aim(t, usable(t, e));
    },
    // 1: typed in by the browser next, 2: with line breaks; 0: set already (a date, a slider); 'tick': a tick box
    ready(t, v, key) {
      let e = find(t);
      if (!isField(e) && !e.isContentEditable) e = (e.control && isField(e.control) ? e.control : [...e.querySelectorAll('input:not([type=hidden]),textarea,[contenteditable=""],[contenteditable=true]')].find(seen)) || e;
      if (tickable(e)) return 'tick';
      if (e.type === 'file') throw `\`${t}\` takes a file: use \`upload ${t} <file>\``;
      if (off(e)) usable(t, e);
      if (e.readOnly) {
        // (a date picker's field is often read-only by hand and set by its own script)
        throw `\`${t}\` can't be typed in (it is read-only): click it and choose from what opens`;
      }
      if (e.tagName === 'SELECT') throw `\`${t}\` is a choice: use \`select ${t} <option>\``;
      if (/^(date|time|month|week|datetime-local|color|range)$/.test(e.type)) {
        const old = e.value; set(e, v);
        if (e.value !== v && !(e.type === 'range' && +e.value === +v)) { const got = e.value; set(e, old); throw `\`${v}\` isn't a value for a ${e.type} field${{ date: ' (it wants 2026-12-31)', time: ' (it wants 14:30)', month: ' (it wants 2026-12)', week: ' (it wants 2026-W07)', 'datetime-local': ' (it wants 2026-12-31T14:30)', color: ' (it wants #rrggbb)', range: `: it goes from ${e.min || 0} to ${e.max || 100}${got ? ` (nearest: ${got})` : ''}` }[e.type]}`; }
        return 0;
      }
      if (!('value' in e) && !e.isContentEditable) throw `\`${t}\` isn't a field`;
      view(e); e.focus();
      if (key) e.style.webkitTextSecurity = 'disc'; // a key isn't for whoever looks at the page
      if (e.select) e.select(); else e.ownerDocument.getSelection().selectAllChildren(e);
      window.__chuck_last = e;
      return e.tagName === 'TEXTAREA' || e.isContentEditable ? 2 : 1;
    },
    // what the field holds now, when that isn't what was typed
    holds(v) {
      const e = window.__chuck_last, bare = x => (x || '').replace(/\s+/g, '').toLowerCase();
      if (!e || !e.isConnected || !('value' in e) || e.type === 'password' || bare(e.value) === bare(v)) return '';
      return e.value;
    },
    select(t, v) {
      const e = find(t), w = tidy(v).toLowerCase();
      if (e.tagName !== 'SELECT') throw `\`${t}\` isn't a drop-down list`;
      usable(t, e);
      const o = [...e.options].find(o => tidy(o.text).toLowerCase() === w || o.value === v) || [...e.options].find(o => tidy(o.text).toLowerCase().includes(w));
      if (!o) throw `no option \`${v}\`; there are: ${[...e.options].slice(0, 30).map(o => tidy(o.text)).join(' | ')}`;
      if (e.multiple) { o.selected = !o.selected; for (const n of ['input', 'change']) e.dispatchEvent(new Event(n, { bubbles: true })); } else set(e, o.value);
      return tidy(o.text);
    },
    file(t) { const e = find(t); const f = e.type === 'file' ? e : e.querySelector('input[type=file]') || (e.control && e.control.type === 'file' && e.control); if (!f) throw `\`${t}\` doesn't take files`; return f; },
  };
})()
