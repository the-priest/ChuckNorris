(() => {
  // what a person can click or type into, numbered; kept for the next actions
  const SEL = 'a[href],button,input:not([type=hidden]),select,textarea,summary,[role=button],[role=link],[role=checkbox],' +
    '[role=radio],[role=tab],[role=menuitem],[role=option],[role=switch],[role=combobox],[role=textbox],[role=searchbox],' +
    '[role=menuitemcheckbox],[role=menuitemradio],[role=treeitem],[role=slider],[role=spinbutton],area[href],' +
    '[contenteditable=""],[contenteditable=true],[contenteditable=plaintext-only],[onclick]';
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
  const hand = e => !e.closest('label') && !/^(?:gridcell|cell|columnheader|row)$/.test(e.getAttribute('role') || '') && style(e).cursor === 'pointer' && !(e.parentElement && style(e.parentElement).cursor === 'pointer') && !e.closest(SEL);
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
  // by what it is known again when the page has drawn it anew
  const sign = e => `${kind(e)}|${name(e)}`;
  // a window of the page's own that lies over the rest and has to be dealt with first
  const modal = () => {
    const all = roots().flatMap(r => [...r.querySelectorAll('dialog[open],[aria-modal=true],[role=dialog],[role=alertdialog]')]).filter(drawn)
      .filter(e => e.matches('[aria-modal=true],[role=alertdialog]') || e.tagName === 'DIALOG' && e.matches(':modal') || (r => r.width * r.height > innerWidth * innerHeight * 0.1)(e.getBoundingClientRect()) && /fixed|absolute/.test(style(e).position + style(e.parentElement || e).position));
    return all[all.length - 1] || null;
  };
  const titled = e => tidy(e.getAttribute('aria-label') || (h => h && h.innerText)(e.querySelector('h1,h2,h3,h4,[role=heading],legend')) || e.innerText).slice(0, 70);
  // the words on the page, line by line
  const lines = () => roots().map(r => (r.body || r)).flatMap(b => (b.innerText !== undefined ? b.innerText : [...b.children].map(c => c.innerText || '').join('\n')).split('\n')).map(tidy).filter(Boolean).slice(0, 4000);
  // what changes by itself (a clock, a ticker): seen to change while nobody did anything, more than once
  const shape = t => t.replace(/\d+/g, '#');
  const idle = () => {
    const was = window.__chuck_idle, now = lines(), noise = window.__chuck_noise = window.__chuck_noise || {};
    if (was) { const had = new Set(was); new Set(now.filter(t => !had.has(t)).map(shape)).forEach(s => { noise[s] = (noise[s] || 0) + 1; }); }
    window.__chuck_idle = now;
  };
  // is it still at work: loading, or showing that it is?
  const busy = () => document.readyState === 'loading' || roots().some(r => [...r.querySelectorAll('[aria-busy=true],progress,[role=progressbar],[class*=spinner i],[class*=loading i],[class*=skeleton i]')].some(drawn)) || /(?:^|\n)\s*(?:loading|please wait|laden|wird geladen|učitava\S*|chargement|cargando)\b[^\n]{0,20}(?:\n|$)/i.test((document.body || {}).innerText || '');
  // does something have the cursor that takes text?
  const cursor = () => {
    let e = document.activeElement;
    while (e && (e.shadowRoot && e.shadowRoot.activeElement || e.tagName === 'IFRAME')) {
      if (e.tagName !== 'IFRAME') { e = e.shadowRoot.activeElement; continue; }
      try { if (!e.contentDocument) return e; e = e.contentDocument.activeElement; } catch (_) { return e; /* another site's: it may well */ }
    }
    return e && (e.isContentEditable || e.tagName === 'TEXTAREA' || e.tagName === 'SELECT' || e.tagName === 'INPUT' && !/^(submit|button|reset|image|checkbox|radio|file|range|color)$/.test(e.type)) ? e : null;
  };
  // the question about cookies: what turns down all that can be turned down
  const NO = new RegExp('^\\W*(?:(?:reject|decline|refuse|deny|disagree)(?: (?:all|optional|non-?essential|additional|cookies?|and close|unnecessary|everything|to all))*|(?:use |accept |allow |continue with )?(?:only )?(?:strictly )?(?:necessary|essential|required)(?: cookies?)?(?: only)?|continue without (?:accepting|agreeing)|i do not (?:accept|agree)|' +
    '(?:alle(?:s)? )?(?:cookies )?ablehnen|(?:nur|only) (?:notwendige|erforderliche|essenzielle|technisch notwendige).*|tout refuser|(?:je )?refuser?(?: tout| tous les cookies)?|continuer sans accepter|rechazar(?: todo| todas)?(?: las cookies)?|solo (?:las )?(?:necesarias|esenciales).*|rifiuta(?: tutto| tutti)?|solo (?:necessari|essenziali)|' +
    'odbij(?:am)?(?: sve)?|samo (?:nužn|neophodn|obavezn)\\S*(?: kolačić\\S*)?|(?:alles )?weigeren|recusar(?: tudo| todos)?|rejeitar(?: tudo| todos)?|odrzuć(?: wszystkie| wszystko)?|avvisa(?: alla)?|afvis(?: alle)?)\\W*$', 'i');
  const ABOUT = /cookie|consent|gdpr|kolačić|einwilligung|datenschutz|privacy|données personnelles|partners? (?:store|use|process)/i;
  const consent = () => {
    for (const e of every()) {
      if (e.tagName === 'A' && /^https?:/.test(e.getAttribute('href') || '') || !NO.test(tidy(e.innerText || e.value || e.getAttribute('aria-label')))) continue;
      for (let p = e.parentElement || (e.getRootNode().host || {}).parentElement, i = 0; p && i < 9 && p.tagName !== 'BODY'; p = p.parentElement || (p.getRootNode().host || null), i++) {
        const t = tidy(p.innerText || p.textContent);
        if (t.length > 6000) break;
        if (ABOUT.test(t) || ABOUT.test(p.id + ' ' + p.className)) { const n = tidy(e.innerText || e.value || e.getAttribute('aria-label')); e.click(); return n.slice(0, 60); }
      }
      // (a frame that is nothing but this question)
      if (window !== top && ABOUT.test(document.body.innerText.slice(0, 6000))) { const n = tidy(e.innerText); e.click(); return n.slice(0, 60); }
    }
    return '';
  };
  const state = e => `${!!on(e)}|${e.value === undefined ? '' : e.value}`;
  // which of several that are called the same: the row, the card or the question it belongs to
  const whose = e => {
    const own = name(e), group = e.type === 'radio' && (e.closest('fieldset,[role=radiogroup]'));
    if (group) { const t = tidy((group.querySelector('legend') || {}).innerText || group.getAttribute('aria-label') || (group.getRootNode().getElementById(group.getAttribute('aria-labelledby') || '-') || {}).innerText); if (t) return t.slice(0, 60); }
    for (let p = e.parentElement || (e.getRootNode().host || null), i = 0; p && i < 12 && p.tagName !== 'BODY'; p = p.parentElement || (p.getRootNode().host || null), i++) {
      const t = tidy(p.innerText), rest = tidy(t.split(own).join(' '));
      if (/\p{L}{2}|\d{2}/u.test(rest)) return rest.length < 400 ? rest.slice(0, 60) : '';
    }
    return '';
  };
  const line = (e, i, more) => {
    let s = `[${i}] ${kind(e)} "${name(e)}"${more ? ` of "${more}"` : ''}`;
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
  // exactly these words and no others
  const exactly = (w, as) => {
    for (const r of roots()) {
      const all = [...(r.body || r).querySelectorAll('*')].filter(e => !e.children.length || e.children.length < 4).filter(e => !/^(SCRIPT|STYLE|OPTION|TITLE)$/.test(e.tagName) && (e.textContent || '').length < w.length + 40 && tidy(e.textContent).toLowerCase() === w && drawn(e));
      const same = all.filter(e => tidy(e.textContent) === as);
      if (same.length) return same.find(e => !e.children.length) || same[same.length - 1];
      if (all.length) return all[all.length - 1].children.length ? all[all.length - 1] : all[0];
    }
    return null;
  };
  // what has just opened to choose from: a list of suggestions, a menu
  const popups = () => roots().flatMap(r => [...r.querySelectorAll('[role=listbox],[role=menu],[role=tree][aria-expanded=true]')]).filter(drawn);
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
      // (a day of a calendar, a page's number, a key of a calculator: what is meant is the one that says 12)
      const says = () => every().filter(x => tidy(body(x).innerText) === n[1]), own = e && tidy(body(e).innerText);
      if (!e) { const s = says(); if (s.length === 1) return s[0]; throw `there is no [${n[1]}] on the page as you last saw it${s.length ? `, and ${s.length} that say "${n[1]}"` : ''}`; }
      if (!t.includes('[') && /^\d+$/.test(own) && own !== n[1] && says().length) throw `[${n[1]}] in the list is the one that says "${own}", and another one says "${n[1]}": \`click "${n[1]}"\` for the one that says it, \`click [${n[1]}]\` for that of the list`;
      // is it still the one that was seen? Pages draw their buttons anew all the time, and use one again for another row
      const at = n[1] - 1 - (window.__chuck_from || 0), [was, of] = (window.__chuck_was || [])[at] || ['', ''];
      const still = x => sign(x) === was && (!of || whose(x) === of);
      if (e.isConnected && (still(e) || sign(e).split('|')[0] === was.split('|')[0] && !of && e === window.__chuck_last)) return e;
      const same = every().filter(still);
      if (same.length === 1 || same.length && !of && every().filter(x => sign(x) === was).length === (window.__chuck_often || {})[was]) return same[0];
      // (only its own words are different now: "Follow" is "Following", a counter went up)
      if (e.isConnected && !of) return e;
      throw `[${n[1]}] is gone: the page changed since you saw it (look again)${of ? `. It was "${was.split('|')[1]}" of "${of}"` : ''}`;
    }
    // "Search", "Details", "Address": the words on a button before the tag of that name
    const plain = /^[a-z]+$/i.test(t), c = !plain && chosen(t);
    if (c) return c;
    const w = words(t), all = w ? every() : [];
    const at = e => [name(e), tidy(body(e).innerText), tidy(e.value)].map(x => x.toLowerCase());
    const part = () => all.filter(e => at(e).some(x => x.includes(w))).sort((a, b) => tidy(a.innerText).length - tidy(b.innerText).length)[0];
    // `Delete in Anna Kovač`, `Yes in Do you smoke?`: of those called so, the one that belongs to it
    const of = !all.some(e => at(e).includes(w)) && /^(.+?)\s+(?:in|near|of|for|next to|under|beside)\s+(.+)$/i.exec(t.replace(/^text=/, ''));
    if (of) {
      const [a, b] = [words(of[1]), words(of[2])];
      const cell = (() => {
        // `Price in Car 12`: the column of that name, in the row with these words
        const rows = roots().flatMap(r => [...r.querySelectorAll('tr,[role=row]')]).filter(drawn), says = r => tidy(r.innerText).toLowerCase();
        const cells = r => [...r.querySelectorAll('td,th,[role=gridcell],[role=cell],[role=columnheader],[role=rowheader]')];
        const row = rows.filter(r => cells(r).some(c => tidy(c.innerText).toLowerCase() === b))[0] || rows.filter(r => says(r).includes(b) && !r.querySelector('th[scope=col],[role=columnheader]')).sort((x, y) => says(x).length - says(y).length)[0];
        if (!row) return null;
        const grid = row.closest('table,[role=grid],[role=table],[role=treegrid]') || document;
        const head = [...grid.querySelectorAll('th,[role=columnheader]')].find(h => tidy(h.innerText).toLowerCase() === a);
        if (!head) return null;
        const n = head.getAttribute('aria-colindex'), i = row.getAttribute('aria-rowindex');
        // (some draw a row in several pieces, one beside the other)
        const own = i ? [...grid.querySelectorAll(`[role=row][aria-rowindex="${i}"]`)].flatMap(cells) : cells(row);
        return (n && own.find(c => c.getAttribute('aria-colindex') === n)) || (head.cellIndex >= 0 && cells(row)[head.cellIndex]) || null;
      })();
      if (cell) return cell;
      const mine = all.filter(e => at(e).includes(a));
      const some = mine.length ? mine : all.filter(e => at(e).some(x => x.includes(a)));
      // ("beta" is the row of beta before that of beta-old)
      const own = t => new RegExp(`(?:^|[\\s"'(,:;/])${b.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?:$|[\\s"'),:;!?/]|\\.(?:\\s|$))`).test(t);
      const far = e => {
        const all = [];
        for (let p = e.parentElement, i = 0; p && i < 14 && p.tagName !== 'BODY'; p = p.parentElement, i++) { const t = tidy(p.innerText).toLowerCase(); if (t.includes(b)) { all.push(i + (own(t) ? 0 : 0.5)); if (own(t)) break; } }
        return all.length ? Math.min(...all) : 99;
      };
      const best = some.map(e => [e, far(e)]).sort((x, y) => x[1] - y[1]);
      if (best.length && best[0][1] < 99 && (best.length < 2 || best[0][1] < best[1][1])) return best[0][0];
    }
    // (a list that is open is what is meant: not the same word somewhere else on the page)
    for (const p of w ? popups() : []) { const e = [...p.querySelectorAll('[role=option],[role=menuitem],[role=menuitemradio],[role=menuitemcheckbox],li,a,button')].filter(drawn), o = e.find(x => tidy(x.innerText).toLowerCase() === w) || e.find(x => tidy(x.innerText).toLowerCase().includes(w)); if (o) return o; }
    const field = cursor(), waits = field && field.getAttribute('aria-expanded') === 'true' && busy();
    const whole = all.find(e => at(e).includes(w)) || (!waits && w && exactly(w, tidy(t.replace(/^text=/, '').replace(/^["']|["']$/g, ''))));
    if (whole) return whole;
    if (waits && !part()) throw `nothing here matches \`${t}\`: what it suggests is still loading`;
    return (plain && (/^[A-Z]/.test(t) ? part() || chosen(t) : chosen(t))) || part()
      || (w && [shows(w)].find(e => e && e.tagName !== 'BODY')) || (() => { const near = close(w, all); throw `nothing here matches \`${t}\`${near ? `; there is ${near}` : ''}`; })();
  };
  // what is called nearly so
  const close = (w, all) => {
    const own = new Set(w.split(/[^\p{L}\p{N}]+/u).filter(x => x.length > 2));
    const score = n => { const b = n.toLowerCase().split(/[^\p{L}\p{N}]+/u); return [...own].filter(x => b.some(y => y.length > 2 && (y.startsWith(x.slice(0, 4)) || x.startsWith(y.slice(0, 4))))).length; };
    const seen = new Set();
    return all.map(e => [name(e), score(name(e))]).filter(x => x[0] && x[1] && !seen.has(x[0]) && seen.add(x[0])).sort((a, b) => b[1] - a[1]).slice(0, 4).map(x => `"${x[0].slice(0, 50)}"`).join(', ');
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
  // the boxes for `n` letters that begin with the one that was filled
  const boxes = n => {
    const e = window.__chuck_last, most = e && e.maxLength;
    if (!e || !e.isConnected || !(most > 0)) return null;
    for (let p = e.parentElement, i = 0; p && i < 6; p = p.parentElement, i++) {
      const all = [...p.querySelectorAll('input')].filter(x => x.maxLength === most && drawn(x)), own = all.slice(all.indexOf(e), all.indexOf(e) + Math.ceil(n / most));
      if (all.includes(e) && own.length * most >= n) return own;
    }
    return null;
  };
  const usable = (t, e) => { if (off(e)) throw `\`${t}\` is greyed out now: something has to be filled in, ticked or loaded first`; return e; };
  // Is this still what was meant? A list may have used its button for another row since.
  const meant = (t, e) => { try { return e.isConnected && (/^\s*\[?\d+\]?\s*$/.test(t) || !/\s(?:in|near|of|for|next to|under|beside)\s/i.test(t) ? find(t) === e || !/\d/.test(t) && at1(e) === window.__chuck_name : find(t) === e); } catch (_) { return false; } };
  const at1 = e => sign(e) + '|' + whose(e);
  // From the press on: has it moved since, by itself? Not where the press did something: that is never done twice.
  // `astir`: what moved about on the page before the mouse came near. That goes on, and says nothing about the press.
  const pressed = (e, astir) => {
    const place = () => { const r = body(e).getBoundingClientRect(); return `${Math.round(r.left)},${Math.round(r.top)}`; }, was = place();
    let did = false, over = false;
    const does = l => { if (l.some(m => !(m.type === 'attributes' && m.attributeName === 'style' && astir.has(m.target)))) did = true; };
    const o = new MutationObserver(does);
    for (const r of new Set([document, e.getRootNode()])) o.observe(r, { subtree: true, childList: true, characterData: true, attributes: true });
    const end = taken => { if (over) return; over = true; if (taken) did = true; does(o.takeRecords()); o.disconnect(); };
    return { over: end, slid(x, y) {
      end(false);
      // (or it was gone already when the press came, and that went to what it stands in)
      const r = body(e).getBoundingClientRect(), beside = x < r.left - 1 || x > r.right + 1 || y < r.top - 1 || y > r.bottom + 1;
      return !did && e.isConnected && (place() !== was || beside);
    } };
  };
  // The click itself is looked at in the page, in the moment it arrives: if it would hit something else by now, it hits nothing.
  const guard = (t, e, astir) => {
    const w = e.ownerDocument.defaultView, kinds = ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click', 'dblclick', 'contextmenu'];
    let bad = null, down = null;
    window.__chuck_clicked = window.__chuck_slid = false;
    window.__chuck_words = document.body ? document.body.innerText : '';
    const look = ev => {
      if (!ev.isTrusted) return;
      // (drawn anew between the press and the letting go, the button gets no click: the browser gives it to what lies around it)
      if (ev.type === 'click' && !bad) {
        const path = ev.composedPath();
        let now = null; try { now = find(t); } catch (_) { /* it is gone, by its own doing */ }
        window.__chuck_clicked = [e, body(e), now, now && body(now), ...(e.labels || [])].some(x => x && path.includes(x));
      }
      if (bad === null) {
        const path = ev.composedPath(), b = body(e), on = path.includes(b) || path.includes(e) || e.labels && [...e.labels].some(l => path.includes(l)) || path[0] && path[0].contains && path[0].contains(b);
        bad = !on ? 'missed' : !meant(t, e) ? 'other' : '';
        window.__chuck_hit = !bad || bad;
        if (!bad) down = pressed(e, astir);
      }
      if (down && ev.type === 'mousedown') setTimeout(() => down.over(ev.defaultPrevented));
      // (the page grew between the press and the letting go, and pushed it away from under the mouse: no click comes of that)
      if (down && ev.type === 'mouseup') window.__chuck_slid = !ev.composedPath().includes(body(e)) && down.slid(ev.clientX, ev.clientY);
      // (beside it: nothing was meant to be there. On another row's button: that is the harm)
      if (bad) { ev.preventDefault(); ev.stopImmediatePropagation(); }
    };
    kinds.forEach(k => w.addEventListener(k, look, true));
    if (window.__chuck_unguard) window.__chuck_unguard();
    window.__chuck_unguard = () => { kinds.forEach(k => w.removeEventListener(k, look, true)); window.__chuck_unguard = null; };
  };
  const aim = async (t, e, lock) => {
    const astir = new Set(), o = new MutationObserver(l => { for (const m of l) astir.add(m.target); });
    if (lock) for (const r of new Set([document, e.getRootNode()])) o.observe(r, { subtree: true, attributes: true, attributeFilter: ['style'] });
    for (let i = 0; i < 6; i++) {
      view(e);
      await settled();
      // (scrolling to it may have made it another one)
      let now = e;
      try { now = find(t); } catch (x) { if (i > 4) { o.disconnect(); throw x; } }
      if (now === e) break;
      e = now;
    }
    window.__chuck_hit = false;
    window.__chuck_last = e;
    window.__chuck_name = at1(e);
    if (window.__chuck_unguard) window.__chuck_unguard();
    for (const m of o.takeRecords()) astir.add(m.target);
    o.disconnect();
    if (lock) guard(t, e, astir); else body(e).addEventListener('pointerdown', () => { window.__chuck_hit = true; }, { once: true, capture: true });
    return spot(e);
  };
  return {
    // what the thing meant by `t`, or at that place, is called
    called(t, x, y) {
      try {
        const e = t ? find(t) : (p => p && (p.closest('button,a,[role=button],input,label') || p))(document.elementFromPoint(x, y));
        return e ? tidy(name(e) || e.innerText || e.value || '').slice(0, 120) : '';
      } catch (_) { return ''; }
    },
    // `from`: how many are numbered before these; `say`: the words on it too
    list(max, from, say) {
      let l = every();
      // what can be used now comes first: a window over the page, then the rest
      const m = from ? null : modal(), within = e => { for (let p = e; p; p = p.parentElement || (p.getRootNode().host || null)) if (p === m) return true; return false; };
      const front = m ? l.filter(within) : [];
      if (front.length) l = [...front, ...l.filter(e => !front.includes(e))];
      window.__chuck = l;
      window.__chuck_from = from || 0;
      // (more than can be told: what is on the screen and around it, and the first of the rest. The numbers stay what they are)
      let pick = l.map((e, i) => i);
      if (l.length > max) {
        const near = pick.filter(i => { const r = body(l[i]).getBoundingClientRect(); return r.bottom > -innerHeight / 2 && r.top < innerHeight * 1.5; }).slice(0, Math.floor(max * 0.75)), have = new Set(near);
        for (const i of pick) { if (have.size >= max) break; have.add(i); }
        pick = [...have].sort((a, b) => a - b);
      }
      const often = {};
      const signs = l.map(sign);
      signs.forEach(k => { often[k] = (often[k] || 0) + 1; });
      window.__chuck_often = often;
      const of = l.map((e, i) => often[signs[i]] > 1 && l.length < 1500 ? whose(e) : '');
      window.__chuck_was = signs.map((k, i) => [k, of[i]]);
      const told = pick.map(i => line(l[i], i + 1 + (from || 0), of[i]));
      idle();
      if (front.length) { if (front.length < told.length) told.splice(front.length, 0, 'behind it, out of reach until it is closed:'); told.unshift(`A WINDOW OF THE PAGE IS OPEN: "${titled(m)}"`); }
      return { n: l.length, lines: told, hidden: from ? [] : tucked(l), text: say && document.body ? document.body.innerText.replace(/\s*\n\s*/g, '\n').slice(0, 900) : '' };
    },
    consent, busy,
    // 1: something takes text; 2: a box for one letter of several (a code): it moves on by itself; 3: it is in a frame of another site
    // Marks exactly these words, as a hand with the mouse would: `not refundable`, or `not refundable in Tickets are` where they stand in several places.
    mark_words(t) {
      const hunt = (w, near) => {
        const got = [], low = near.toLowerCase();
        for (const r of roots()) {
          for (const f of r.querySelectorAll('textarea,input')) if (typeof f.value === 'string' && drawn(f)) for (let i = f.value.indexOf(w); i >= 0; i = f.value.indexOf(w, i + 1)) {
            const line = f.value.slice(f.value.lastIndexOf('\n', i - 1) + 1).split('\n')[0];
            if (line.toLowerCase().includes(low)) got.push(() => { f.focus(); f.setSelectionRange(i, i + w.length); return f.value.slice(f.selectionStart, f.selectionEnd); });
          }
          const blocks = new Map(), it = document.createTreeWalker(r, NodeFilter.SHOW_TEXT);
          for (let n; (n = it.nextNode());) {
            let b = n.parentElement;
            if (!b || /^(SCRIPT|STYLE|TEXTAREA|NOSCRIPT)$/.test(b.tagName)) continue;
            while (b.parentElement && /^inline/.test(getComputedStyle(b).display)) b = b.parentElement;
            if (!blocks.has(b)) blocks.set(b, []);
            blocks.get(b).push(n);
          }
          for (const [b, ns] of blocks) {
            // (a line break in the source, or a hard space, is a space to whoever reads it)
            const all = ns.map(n => n.data).join('').replace(/\s/g, ' ');
            if (!all.includes(w) || !all.toLowerCase().includes(low) || !drawn(b)) continue;
            for (let i = all.indexOf(w); i >= 0; i = all.indexOf(w, i + 1)) got.push(() => {
              const at = (k, end) => { for (const n of ns) { if (k < n.length || end && k === n.length) return [n, k]; k -= n.length; } return [ns[ns.length - 1], ns[ns.length - 1].length]; };
              view(b); const host = b.closest('[contenteditable]:not([contenteditable=false])'); if (host) host.focus({ preventScroll: true });
              const g = document.createRange(); g.setStart(...at(i)); g.setEnd(...at(i + w.length, true));
              const s = getSelection(); s.removeAllRanges(); s.addRange(g); return String(s);
            });
          }
        }
        return got;
      };
      const bare = t.trim().replace(/^["'“](.+)["'”]$/, '$1'), cut = [...bare.matchAll(/["'”]?\s+in\s+["'“]?/g)].reverse();
      let got = hunt(bare, ''), w = bare;
      for (const c of got.length ? [] : cut) { w = bare.slice(0, c.index).replace(/^["'“]/, ''); got = hunt(w, bare.slice(c.index + c[0].length).replace(/["'”]$/, '')); if (got.length) break; }
      if (!got.length) throw `the words \`${bare}\` don't stand on the page like that`;
      if (got.length > 1) throw `\`${w}\` stands there ${got.length} times: \`mark ${w} in <more words of that line>\``;
      return got[0]();
    },
    cursor() { const e = cursor(); return e ? e.tagName === 'IFRAME' ? 3 : (e.maxLength > 0 && e.maxLength < 3 ? 2 : 1) : 0; },
    // how well something here fits these words: 4 a button or field called just so, 3 just these words, 2 one with them in its name, 1 a text with them
    rank(t) {
      let e;
      try { e = find(t); } catch (_) { return 0; }
      const w = words(t), usable = every().includes(e), same = [name(e), tidy(body(e).innerText), tidy(e.value)].some(x => x.toLowerCase() === w);
      return usable && same ? 4 : !usable && same ? 3 : usable ? 2 : 1;
    },
    focused() { return document.hasFocus() && !!cursor(); },
    // is there a list much longer than what is drawn of it?
    endless() { return roots().some(r => [...r.querySelectorAll('*')].some(e => e.clientHeight > 60 && e.scrollHeight > 5 * e.clientHeight && /auto|scroll/.test(style(e).overflowY) && e.querySelectorAll('*').length < 3000)); },
    // through all of it until these words are there. Where the lines are numbered, straight to where it has to be
    async hunt(t, ms) {
      const w = words(t), end = performance.now() + ms, frame = () => new Promise(r => { requestAnimationFrame(() => setTimeout(r, 0)); setTimeout(r, 120); });
      const lists = () => [document.scrollingElement, ...roots().flatMap(r => [...r.querySelectorAll('*')]).filter(e => e.scrollHeight > e.clientHeight + 40 && e.clientHeight > 60 && /auto|scroll/.test(style(e).overflowY))].filter(Boolean);
      const here = () => { for (const r of roots()) { const e = inside(r.body || r, w); if (e) return true; } return false; };
      const n = (/\d+/.exec(w) || [])[0], like = n && w.replace(n, '#');
      // (what it shows is drawn a moment after it was moved)
      const drawnAnew = async (e, was) => { const t = performance.now(); do await frame(); while (performance.now() - t < 350 && e.textContent === was); await frame(); };
      // (first wherever the lines are numbered so, then the short lists before the long ones; a scrollbar by itself says nothing)
      const all = lists().filter(e => tidy(e.textContent)).sort((a, b) => a.scrollHeight - b.scrollHeight);
      for (const [e, jump] of [...(n ? all.map(e => [e, true]) : []), ...all.map(e => [e, false])]) {
        const was = e.scrollTop, high = e === document.scrollingElement ? innerHeight : e.clientHeight;
        let still = 0, jumps = 0;
        e.scrollTop = 0;
        await drawnAnew(e, '');
        while (performance.now() < end && still < (jump ? 1 : 4)) {
          if (here()) return true;
          let to = e.scrollTop + high * 0.93;
          if (jump && jumps < 12) {
            // (the same words with another number: how far that is from here)
            const own = [...e.querySelectorAll('*')].filter(x => x.children.length < 8 && x.getBoundingClientRect().height > 0).map(x => [x, tidy(x.innerText).toLowerCase()]).filter(x => x[1].length < 300)
              .map(x => { const m = /\d+/.exec(x[1]); return m && x[1].replace(m[0], '#').startsWith(like) ? [x[0].getBoundingClientRect().top, +m[0]] : null; }).filter(Boolean).sort((a, b) => a[1] - b[1]);
            const a = own[0], b = own[own.length - 1];
            if (a && b && b[1] > a[1] && b[0] > a[0]) { const each = (b[0] - a[0]) / (b[1] - a[1]), far = (+n - a[1]) * each; if (Math.abs(far) > high) { to = Math.max(0, e.scrollTop + far - high / 3); jumps++; } }
          }
          const at = e.scrollTop, text = jump ? e.textContent : '';
          e.scrollTop = to;
          if (jump) await drawnAnew(e, text); else await frame();
          if (jump && !jumps) break; // (nothing in it that is numbered so)
          // (at its end more may be on its way)
          if (Math.abs(e.scrollTop - at) < 2) { still++; await new Promise(r => setTimeout(r, 160)); } else still = 0;
        }
        if (here()) return true;
        e.scrollTop = was;
      }
      return false;
    },
    // the next bit of a list that is only drawn as far as one looks: -> is there more?
    further() {
      const all = [document.scrollingElement, ...roots().flatMap(r => [...r.querySelectorAll('*')]).filter(e => e.scrollHeight > e.clientHeight + 40 && e.clientHeight > 80 && /auto|scroll/.test(style(e).overflowY) && drawn(e))].filter(Boolean);
      let moved = false;
      for (const e of all) { const at = e.scrollTop; e.scrollTop = at + (e === document.scrollingElement ? innerHeight : e.clientHeight) * 0.85; if (e.scrollTop > at + 1) moved = true; }
      return moved;
    },
    upward() { for (const e of [document.scrollingElement, ...roots().flatMap(r => [...r.querySelectorAll('*')]).filter(e => e.scrollTop > 0)]) if (e) e.scrollTop = 0; },
    // as it is before something is done; and what came of it
    mark() {
      idle();
      const m = modal(), w = window.__chuck_mark = { at: location.href, lines: new Set(lines()), modal: m, focus: cursor(), n: 0, last: window.__chuck_last, forms: new Map(roots().flatMap(r => [...r.querySelectorAll('input,select,textarea,[aria-checked],[aria-pressed]')]).slice(0, 600).map(e => [e, state(e)])) };
      try { const o = new MutationObserver(l => { w.n += l.length; }); roots().forEach(r => o.observe(r, { subtree: true, childList: true, characterData: true, attributes: true })); w.o = o; } catch (_) { /* told without */ }
    },
    came() {
      const w = window.__chuck_mark;
      if (!w) return '';
      // what was ticked or set is no word on the page, and it is what was wanted
      const put = [...w.forms].filter(([e, v]) => e.isConnected && state(e) !== v).map(([e]) => tickable(e) || e.getAttribute('aria-checked') || e.getAttribute('aria-pressed') ? `"${called(e)}" is ${on(e) ? 'on' : 'off'}` : e.type === 'password' ? '' : `"${called(e)}" is "${tidy(e.tagName === 'SELECT' ? (e.selectedOptions[0] || {}).text : e.value).slice(0, 60)}"`).filter(Boolean);
      if (w.o) w.n += w.o.takeRecords().length;
      const out = put.length && put.length < 4 ? [`now ${put.join(', ')}`] : [], q = t => `"${t.length > 90 ? t.slice(0, 90) + '…' : t}"`, m = modal(), now = lines(), all = new Set(now);
      if (location.href !== w.at) out.push(`now at ${location.href.slice(0, 140)}`);
      if (m && m !== w.modal) out.push(`opened a window: ${q(titled(m))}`); else if (!m && w.modal) out.push('the window of the page closed');
      const noise = window.__chuck_noise || {}, own = t => (noise[shape(t)] || 0) < 2;
      const fresh = [...new Set(now.filter(t => !w.lines.has(t) && own(t)))], gone = [...w.lines].filter(t => !all.has(t) && own(t));
      if (out.length || fresh.length || gone.length) window.__chuck_idle = now;
      if (fresh.length) out.push(`now there: ${fresh.slice(0, 5).map(q).join(', ')}${fresh.length > 5 ? ` and ${fresh.length - 5} more lines` : ''}`);
      else if (gone.length) out.push(`no longer there: ${gone.slice(0, 3).map(q).join(', ')}${gone.length > 3 ? ` and ${gone.length - 3} more lines` : ''}`);
      if (!w.t || w.n !== w.seen) { w.t = performance.now(); w.seen = w.n; }
      const moving = (() => { try { return document.getAnimations().some(a => a.playState === 'running' && a.effect && a.effect.getComputedTiming().iterations < 9 && a.effect.target && drawn(a.effect.target)); } catch (_) { return false; } })();
      const quiet = performance.now() - w.t > (w.n ? 220 : 420) && !moving, loads = fresh.length && fresh.length < 4 && fresh.every(t => /^(?:loading|please wait|searching|laden|učitava|cargando|chargement)/i.test(t));
      const c = cursor();
      if (c && c !== w.focus && out.length < 2) out.unshift(`the cursor is in "${name(c) || called(c)}"`);
      if (!out.length && w.n) return ['no words on the page changed', quiet];
      return [out.length ? out.join('; ') : document.querySelector('canvas,video') ? '' : 'NOTHING', out.length ? !loads && (quiet || !moving) : quiet];
    },
    unmark() { const w = window.__chuck_mark; if (w && w.o) w.o.disconnect(); window.__chuck_mark = null; },
    // all the words of a part of it
    read(t) {
      const e = t ? chosen(t) || (() => { const x = shows(words(t)); let p = x; while (p && p.parentElement && p.parentElement.tagName !== 'BODY' && tidy(p.innerText).length < 400) p = p.parentElement; return p; })() : document.querySelector('main,[role=main],article') || document.body;
      if (!e) throw `nothing here shows \`${t}\``;
      return e.innerText.replace(/[ \u00a0]+/g, ' ').replace(/\s*\n\s*\n\s*/g, '\n\n').trim();
    },
    // is it there to see: words anywhere on the page, or a selector's
    there(t) {
      const w = words(t);
      if (!/^text=/.test(t)) { try { if (roots().some(r => [...r.querySelectorAll(t)].some(seen))) return true; } catch (_) { /* words */ } }
      return !!w && (!!shows(w) || every().some(e => [name(e), tidy(e.value)].some(x => x.toLowerCase().includes(w))));
    },
    show(t) { const n = /^\[?\d+\]?$/.test(t), e = n ? find(t) : chosen(t) || shows(words(t)); if (!e) throw `nothing here shows \`${t}\``; view(e, 'start'); },
    // where it is once the page has settled after scrolling to it, and a watch for the click reaching it
    async place(t, act, lock) { const e = find(t); if (act) usable(t, e); return aim(t, e, lock); },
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
    press(t) {
      let e = window.__chuck_last;
      if (window.__chuck_unguard) window.__chuck_unguard();
      window.__chuck_hit = true;
      // (found and pressed in one go, with nothing that could come between: of a page that never rests, the one that is there now)
      if (t && !(e && e.isConnected && meant(t, e))) { try { e = usable(t, find(t)); } catch (x) { if (/greyed out/.test(String(x))) throw x; e = null; } }
      if (e && e.isConnected) e.click(); else throw 'nothing here: the page changed in that moment';
    },
    // how the click went: '' it is done, 'again' it hit nothing and is to be aimed anew
    // `left`: a click is to come of it. It was lost where the button was drawn anew under the finger, and nothing at all came of the press, or where it slid away from under it
    hit(left) {
      const h = window.__chuck_hit, e = window.__chuck_last;
      if (window.__chuck_unguard) window.__chuck_unguard();
      const lost = left && h === true && window.__chuck_clicked === false && e && !e.isConnected && document.body && document.body.innerText === window.__chuck_words;
      const slid = left && h === true && window.__chuck_clicked === false && window.__chuck_slid;
      return h === 'other' || h === 'missed' || lost || slid ? 'again' : '';
    },
    // after a click: pressed again if it never got there; and why a form didn't go off
    missed(t) {
      const e = window.__chuck_last;
      if (!e || !e.isConnected) return '';
      if (window.__chuck_hit === false && (!t || meant(t, e))) e.click();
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
      return aim(t, usable(t, e), false);
    },
    // 1: typed in by the browser next, 2: with line breaks; 0: set already (a date, a slider); 'tick': a tick box
    ready(t, v, key) {
      let e = find(t);
      if (!isField(e) && !e.isContentEditable) e = (e.control && isField(e.control) ? e.control : [...e.querySelectorAll('input:not([type=hidden]),textarea,[contenteditable=""],[contenteditable=true]')].find(seen)) || e;
      if (tickable(e)) return 'tick';
      // a date in parts, a box for each
      const whole = isField(e) && drawn(e) && e.tabIndex >= 0 && e.getAttribute('aria-hidden') !== 'true';
      for (let p = e, i = 0; !whole && p && i < 6; p = p.parentElement, i++) {
        const parts = [...p.querySelectorAll('[role=spinbutton]')].filter(x => x.isContentEditable || x.tabIndex >= 0 && x.tagName !== 'INPUT').filter(drawn);
        if (parts.length > 1 && parts.length < 8) {
          const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[T ](\d{1,2}):(\d{2}))?/.exec(v), of = x => (x.getAttribute('aria-label') || x.getAttribute('data-type') || x.getAttribute('data-segment') || '').toLowerCase();
          const two = x => String(x || '').padStart(2, '0');
          const s = iso ? parts.map(x => /year|jahr|godin/.test(of(x)) ? iso[1] : /month|monat|mjesec/.test(of(x)) ? two(iso[2]) : /day|tag|dan/.test(of(x)) ? two(iso[3]) : /hour|stund|sat/.test(of(x)) ? two(iso[4]) : two(iso[5])).join('') : v.replace(/[^\p{L}\d]+/gu, '');
          view(parts[0]); parts[0].focus(); parts[0].click();
          window.__chuck_last = parts[0]; window.__chuck_parts = parts;
          return { keys: s };
        }
        if (p.tagName === 'FORM' || tidy(p.innerText).length > 200) break;
      }
      if (e.type === 'file') throw `\`${t}\` takes a file: use \`upload ${t} <file>\``;
      if (off(e)) usable(t, e);
      if (e.readOnly) {
        // (a date picker's field is often read-only by hand and set by its own script)
        throw `\`${t}\` can't be typed in (it is read-only): click it and choose from what opens`;
      }
      // a slider the page draws itself: where its handle is, and where that value lies
      if (e.getAttribute('role') === 'slider' && !('value' in e) || !('value' in e) && e.closest('[role=slider]')) {
        const s = e.closest('[role=slider]'), [lo, hi, now] = ['aria-valuemin', 'aria-valuemax', 'aria-valuenow'].map(a => +s.getAttribute(a)), to = +v.replace(',', '.').replace(/[^\d.-]/g, '');
        if (!(hi > lo) || !(to >= lo && to <= hi)) throw `\`${v}\` isn't between ${lo} and ${hi}`;
        view(s);
        const r = s.getBoundingClientRect(), upright = s.getAttribute('aria-orientation') === 'vertical', small = Math.max(r.width, r.height) < 60;
        // (the role is on the handle itself, or on all of the slider)
        const track = small ? (() => { for (let p = s.parentElement; p; p = p.parentElement) { const q = p.getBoundingClientRect(); if ((upright ? q.height : q.width) > 80) return q; } return r; })() : r;
        const at = x => upright ? [track.left + track.width / 2, track.bottom - (x - lo) / (hi - lo) * track.height] : [track.left + (x - lo) / (hi - lo) * track.width, small ? r.top + r.height / 2 : track.top + track.height / 2];
        window.__chuck_slider = s;
        return { slide: [small ? [r.left + r.width / 2, r.top + r.height / 2] : at(now), at(to)], to, each: (upright ? -track.height : track.width) / (hi - lo), upright };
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
      if (e.maxLength > 0 && e.maxLength < 3 && v.length > e.maxLength) return 3; // a code, a box for each letter
      return e.tagName === 'TEXTAREA' || e.isContentEditable ? 2 : 1;
    },
    // what the field holds now, when that isn't what was typed
    slid() { return +window.__chuck_slider.getAttribute('aria-valuenow'); },
    parts() { return (window.__chuck_parts || []).map(x => tidy(x.innerText || x.getAttribute('aria-valuetext'))).join(' '); },
    // a code with a box for each letter: what they hold together, from the one that was filled on. null: there are no such boxes (any more)
    boxes(n) {
      const all = boxes(n);
      return all && all.map(x => x.value).join('');
    },
    // One box that hasn't its part of the code gets it, wherever the cursor is just now. What is wrong goes before what is missing:
    // a page that sends the code as soon as it is whole never gets a wrong one. -> was there one?
    box(code) {
      const all = boxes(code.length) || [], part = i => code.slice(i * all[0].maxLength, (i + 1) * all[0].maxLength);
      const off = all.map((e, i) => i).filter(i => all[i].value.toLowerCase() !== part(i).toLowerCase());
      const i = off.find(i => all[i].value) ?? off[0];
      if (i === undefined) return false;
      set(all[i], part(i));
      return true;
    },
    // is the field that was filled still without a letter?
    empty() { const e = window.__chuck_last; return !!e && e.isConnected && 'value' in e && !e.value; },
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
