// The picture of the office computer: a price is typed, and half-way through something comes up. Without movement for those
// who don't want any: then it stands at the moment that counts.
{
  const c = document.getElementById('pc'), x = c.getContext('2d'), still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const rows = [['Pump, hand', '31.00'], ['Rope 8 mm', '14.20'], ['Rope 10 mm', '17.80'], ['Rope 12 mm', '21.60'], ['Rope 12 mm, red', '22.10'], ['Rope 14 mm', '26.90'], ['Sail tape', '9.40'], ['Shackle', '2.60']], typed = '23.50';
  const text = (t, a, b, f = '15px Inter, sans-serif', k = '#1c1c22') => { x.font = f; x.fillStyle = k; x.fillText(t, a, b); }, box = (a, b, w, h, k, s) => { x.fillStyle = k; x.fillRect(a, b, w, h); if (s) { x.strokeStyle = s; x.strokeRect(a + .5, b + .5, w - 1, h - 1); } };
  const draw = (letters, up) => {
    box(0, 0, 820, 430, '#2d6a78'); box(0, 400, 820, 30, '#1b2b30'); text('10:42', 765, 420, '14px Inter, sans-serif', '#fff');
    [['Letters', 34], ['Prices', 134], ['Prices (old)', 234]].forEach(([t, b]) => { box(34, b, 44, 40, '#f3e6b0', '#a93'); text(t, 26, b + 58, '13px Inter, sans-serif', '#fff'); });
    box(130, 22, 660, 362, '#fff', '#445'); box(130, 22, 660, 28, '#3b4a8c'); text((letters ? '* ' : '') + 'Prices - Table', 142, 41, '14px Inter, sans-serif', '#fff'); text('X', 768, 41, 'bold 14px Inter, sans-serif', '#fff');
    box(142, 58, 90, 28, '#e4e4ec', '#99a'); text('Save', 166, 77); box(142, 96, 636, 26, '#dde'); text('Article', 152, 114, 'bold 14px Inter, sans-serif'); text('Price', 560, 114, 'bold 14px Inter, sans-serif');
    rows.forEach(([a, b], i) => { const y = 122 + i * 32, on = i === 3; if (on) box(550, y, 200, 31, '#cfe0ff', '#36c'); text(a, 152, y + 21); text(on && letters ? typed.slice(0, letters) + (up ? '' : '|') : b, 560, y + 21); });
    if (up) { box(225, 150, 390, 146, '#f6f6fa', '#223'); box(225, 150, 390, 27, '#884'); text('System', 237, 169, '14px Inter, sans-serif', '#fff'); text('Updates are ready. Restart now?', 243, 208); text('What isn’t saved is lost.', 243, 231, '13px Inter, sans-serif'); box(372, 252, 94, 29, '#3b4a8c'); text('Restart', 392, 272, '15px Inter, sans-serif', '#fff'); box(486, 252, 94, 29, '#e4e4ec', '#99a'); text('Later', 514, 272); }
  };
  const go = async () => {
    if (document.fonts) await document.fonts.ready;
    if (still) return draw(3, true);
    const wait = ms => new Promise(r => setTimeout(r, ms));
    for (;;) { draw(0, false); await wait(1400); for (const n of [1, 2, 3]) { draw(n, false); await wait(330); } draw(3, true); await wait(5200); while (document.hidden) await wait(500); }
  };
  go();
}
document.querySelectorAll('.copy').forEach(b => b.onclick = async () => {
  try { await navigator.clipboard.writeText(b.previousElementSibling.textContent); b.textContent = 'Copied'; } catch { b.textContent = 'Select it'; getSelection().selectAllChildren(b.previousElementSibling); }
  setTimeout(() => { b.textContent = 'Copy'; }, 1800);
});
