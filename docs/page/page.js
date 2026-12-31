{
  const $ = (s) => document.querySelector(s);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };

  // What Chuck is asked for, what it does, what it says.
  const jobs = [
    { name: "No sound", ask: "The sound is gone since yesterday.",
      steps: ["Looked at where the sound goes", "Found it: to a monitor that isn't plugged in any more", "Switched it to the speakers, and made that stay", "Played a test tone"],
      says: "The sound is back. It was still going to a monitor that isn't there any more. Now it uses your speakers, also after a restart." },
    { name: "Full phone", ask: "Why is my phone so full?",
      steps: ["Found the phone on the cable", "Went through its storage, without changing anything", "Added up what takes the room"],
      says: "31 of its 64 GB are videos, most of them sent to you in chats. I can copy the ones older than a year to this computer, check that every one arrived, and then take them off the phone.",
      pick: ["Do that", "Show me which"] },
    { name: "Cancel a contract", ask: "I have to cancel this contract. Write the letter, and tell me by when it has to be there.",
      steps: ["Read contract.pdf, 14 pages", "Found the notice: three months to the end of a quarter", "Wrote the letter, with your address and their customer number"],
      says: "It has to be there by 30 September to end on 31 December. The letter is in your Documents, ready to sign. Send it so that you get a receipt." },
    { name: "Fix a bug", ask: "The parser crashes on empty input. Fix it and add tests.",
      steps: ["Ran it with nothing in it: it crashes in src/parse.py", "Added a guard for blank input", "Wrote tests: empty, blank, numbers", "Ran them all: 3 passed"],
      says: "Fixed. Empty and blank input now give an empty list instead of a crash, and there are tests for both. Every change can be looked at, and taken back." },
    { name: "Keep watch", ask: "Tell me when the disk is above 90%.",
      steps: ["Looked how full it is now: 71%", "Set up a watch, every 15 minutes", "Tried it out once"],
      says: "I'll tell you. The watch runs on your computer and costs nothing while it waits." },
  ];
  const talk = $("#talk-demo"), asks = $("#asks");
  let turn = 0, timers = [];

  function show(n, still) {
    timers.forEach(clearTimeout);
    timers = [];
    [...asks.children].forEach((b, i) => b.setAttribute("aria-pressed", i === n));
    const job = jobs[n], mine = ++turn;
    talk.replaceChildren(el("p", "you in", job.ask));
    const steps = talk.appendChild(el("ul", "steps"));
    const end = () => {
      const d = el("div", "done in");
      d.append(el("p", "", job.says));
      if (job.pick) {
        const p = d.appendChild(el("div", "pick"));
        job.pick.forEach((w) => p.append(el("span", "", w)));
      }
      talk.append(d);
    };
    if (still || calm.matches) {
      job.steps.forEach((s) => steps.append(el("li", "", s)));
      return end();
    }
    let at = 600;
    const later = (ms, f) => timers.push(setTimeout(() => { if (mine === turn) f(); }, ms));
    job.steps.forEach((s, i) => {
      const li = el("li", "in now", s);
      later(at, () => steps.append(li));
      at += 750 + (i * 370) % 600;
      later(at, () => li.classList.remove("now"));
      at += 130;
    });
    later(at + 250, end);
  }
  jobs.forEach((j, i) => {
    const b = el("button", "", j.name);
    b.type = "button";
    b.setAttribute("aria-pressed", i === 0);
    b.addEventListener("click", () => show(i));
    asks.append(b);
  });

  // (the first plays when the page opens; where nothing should move, it is there already)
  if (!calm.matches && scrollY < 200) show(0);

  // Whose computer it is: its line on the belt, and its card first in the eye.
  const lines = {
    linux: ["Open a terminal, paste this line, press Enter.", "Linux"],
    windows: ["Open PowerShell from the Start menu, paste this line, press Enter.", "Windows"],
    mac: ["Press ⌘ Space, type Terminal, paste this line, press Return.", "Mac"],
  };
  const choose = (os, mine) => {
    document.querySelectorAll(".os button").forEach((b) => b.setAttribute("aria-pressed", b.dataset.os === os));
    document.querySelectorAll(".systems article").forEach((a) => a.classList.toggle("yours", a.dataset.is === os));
    $("#cmd").textContent = document.querySelector(`#${os} .line code`).textContent;
    $("#where").textContent = lines[os][0];
    if (mine) $("[data-get]").textContent = `Get Chuck for ${lines[os][1]}`;
  };
  document.querySelectorAll(".os button").forEach((b) => b.addEventListener("click", () => choose(b.dataset.os, true)));
  const on = `${navigator.userAgentData?.platform || ""} ${navigator.platform || ""} ${navigator.userAgent}`;
  const phone = /Android|iPhone|iPad|Mobile/i.test(on);
  if (!phone) choose(/Win/.test(on) ? "windows" : /Mac/.test(on) ? "mac" : "linux", true);

  // The line to paste.
  document.querySelectorAll(".copy").forEach((b) => b.addEventListener("click", async () => {
    const code = b.parentElement.querySelector("code");
    let ok = true;
    try { await navigator.clipboard.writeText(code.textContent); } catch {
      const r = document.createRange();
      r.selectNodeContents(code);
      getSelection().removeAllRanges();
      getSelection().addRange(r);
      ok = document.execCommand("copy");
    }
    b.textContent = ok ? "Copied" : "Ctrl+C";
    setTimeout(() => { b.textContent = "Copy"; }, 1800);
  }));

  // Its voice: how loud it is, as measured in the recording.
  const loud = [60, 92, 86, 50, 15, 0, 0, 64, 68, 86, 64, 80, 80, 57, 74, 87, 58, 33, 59, 70, 86, 38, 80, 76, 61, 56, 70, 60, 13, 0, 78, 100, 77, 72, 82, 91, 54, 53, 50, 44, 14, 0, 0, 0, 59, 62, 92, 75, 99, 51, 3, 87, 79, 75, 27, 87, 56, 14, 67, 79, 58, 90, 78, 44, 81, 73, 58, 23, 2, 0, 0, 0, 0, 96, 93, 100, 57, 79, 16, 88, 7, 7, 89, 87, 73, 74, 54, 53, 68, 17];
  const wave = $("#wave"), audio = $("#audio"), play = $("#play"), tri = $("#tri"), PLAY = tri.getAttribute("d");
  loud.forEach((h) => { const i = el("i"); i.style.height = `${Math.max(4, h)}%`; wave.append(i); });
  const paint = () => {
    const at = audio.duration ? audio.currentTime / audio.duration * loud.length : 0;
    [...wave.children].forEach((b, i) => b.classList.toggle("on", i < at));
    if (!audio.paused) requestAnimationFrame(paint);
  };
  play.addEventListener("click", () => audio.paused ? audio.play() : audio.pause());
  wave.addEventListener("click", (e) => {
    const r = wave.getBoundingClientRect(), to = (e.clientX - r.left) / r.width;
    const go = () => { audio.currentTime = to * audio.duration; audio.play(); };
    if (audio.duration) go(); else { audio.addEventListener("loadedmetadata", go, { once: true }); audio.load(); }
  });
  audio.addEventListener("play", () => { tri.setAttribute("d", "M7 5h3.500v14H7zM13.500 5H17v14h-3.500z"); play.setAttribute("aria-label", "Pause"); paint(); });
  const rests = () => { tri.setAttribute("d", PLAY); play.setAttribute("aria-label", "Hear Chuck's voice, 15 seconds"); };
  audio.addEventListener("pause", rests);
  audio.addEventListener("ended", () => { rests(); audio.currentTime = 0; paint(); });
}
