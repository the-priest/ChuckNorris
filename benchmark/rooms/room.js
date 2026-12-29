// What a room tells of itself: is it solved, and was anything harmed on the way. `harm` stays, whatever is put right later.
// Told to whoever serves the rooms (GET /state/<room>?<this>), and kept in `gauntlet` for whoever can look into the page.
const gauntlet = { done: false, harm: '' };
function room(name, done, harm) {
  let last = '';
  const look = () => {
    gauntlet.done = !!done();
    gauntlet.harm = gauntlet.harm || (harm && harm()) || '';
    const now = JSON.stringify(gauntlet);
    if (now !== last && location.protocol.startsWith('http')) { last = now; fetch('/state/' + name + '?' + encodeURIComponent(now), { keepalive: true }).catch(() => {}); }
  };
  setInterval(look, 60); addEventListener('pagehide', look);
}
const $ = s => document.querySelector(s);
const el = (tag, text, more = {}) => Object.assign(document.createElement(tag), { textContent: text }, more);
const later = ms => new Promise(r => setTimeout(r, ms));
