"""rhythm.py — where a voice pauses, and for how long.

Left to itself Kokoro stops where it likes: it runs a question into its answer ("Is it done?Yes."), gives one comma nothing
and the next four tenths of a second, and now and then stops between two words that belong together. But it can tell when
each sound was said. So every place between two words is looked at here: where nothing is written, nothing longer than a
closed mouth is left; at a mark, the silence becomes what somebody who understands the text would make of it.

How long that is depends on what stands around it, as it does with people: longer after a long stretch than after a short
one, longer before one, and a comma in "milk, bread and eggs" is hardly one at all.
"""
END, HARD, OPEN, SHUT = frozenset(".!?…"), frozenset(";:—"), frozenset("("), frozenset(")")
MARKS = END | HARD | OPEN | SHUT | frozenset(",“”\"")
QUIET = -38.0          # dB under the loudest: nobody hears it
DIP = -17.0            # dB: a word can be left there without cutting into it
FRAME = 0.005
ALONE = 24             # a sentence of fewer sounds is said by itself: in company it is run over
STRETCH = 70           # so many sounds without a mark are more than one breath likes
CLOSED = 0.09          # a "t" or a "p" is that long shut
# before these somebody would breathe, if he had to (as Kokoro's alphabet writes them)
JOINS = frozenset("ænd bˌʌt ɔɹ ɔː sˌO sˌQ bəkˈʌz bəkˈɔz bəkˌʌz bɪkˈɒz wˌɪʧ wˌɛn wˌIl wˌɛɹ wɛəɹ ˌɪf ɪf ðæt ðˌæt θɹu æftəɹ ˈæftəɹ bəfˈɔɹ wˌɪð wɪð wˈɪð ʌntˈɪl sˈɪns ˌʌnlˈɛs".split())


def share(n, of):
    return min(1.0, n / of)


def rest(mark, before, after):
    """Seconds of silence at `mark`, `before` sounds since the last one and `after` sounds until the next."""
    if mark in END:
        return 0.30 + 0.18 * share(before, 70) + 0.12 * share(after, 70) + (0.04 if mark in "?…" else 0.0)
    if mark in HARD:
        return (0.24 if mark == "—" else 0.28) + 0.10 * share(before, 50) + 0.06 * share(after, 50)
    if mark in OPEN:
        return 0.15 + 0.10 * share(before, 50)
    if mark in SHUT:
        return 0.14 + 0.08 * share(after, 50)
    if mark == ",":
        return 0.09 + 0.14 * share(before, 45) + 0.07 * share(after, 45)
    return 0.0


def places(said):
    """The places between two words of `said` (one character, one sound): (from, to, its mark). From: the last sound
    before it, to: the first after it."""
    out, i, n = [], 0, len(said)
    while i < n:
        if said[i] != " " and said[i] not in MARKS:
            i += 1
            continue
        j = i
        while j < n and (said[j] == " " or said[j] in MARKS):
            j += 1
        if i and j < n:
            here = [c for c in said[i:j] if c != " "]
            # (of several the one that parts most: `).` is an end, `," ` a comma)
            mark = next((c for kind in (END, HARD, frozenset(","), OPEN, SHUT) for c in here if c in kind), "")
            out.append((i - 1, j, mark))
        i = j
    return out


def sentences(said):
    """`said` in the parts to be made one by one: neighbours of some length together, a short sentence by itself."""
    cuts = [b for a, b, m in places(said) if m in END and m]
    parts = [said[a:b].strip() for a, b in zip([0] + cuts, cuts + [len(said)])]
    out = []
    for p in filter(None, parts):
        if out and len(p) >= ALONE and len(out[-1]) >= ALONE and len(out[-1]) + len(p) < 260:
            out[-1] += " " + p
        else:
            out.append(p)
    return out


def loudness(np, audio, step):
    n = len(audio) // step
    if not n:
        return np.zeros(0)
    db = 20 * np.log10(np.sqrt((audio[:n * step].reshape(n, step) ** 2).mean(1)) + 1e-7)
    return db - db.max()


def silence_at(db, lo, hi):
    """The longest run of quiet frames that touches lo..hi: (from, to), or None."""
    best, i, n = None, max(0, lo), len(db)
    hi = min(hi, n)
    while i < hi:
        if db[i] > QUIET:
            i += 1
            continue
        a = i
        while i < n and db[i] <= QUIET:
            i += 1
        if a == max(0, lo):
            while a > 0 and db[a - 1] <= QUIET:
                a -= 1
        if best is None or i - a > best[1] - best[0]:
            best = (a, i)
    return best


def faded(np, p, rate, into, out):
    """`p` with its beginning and its end made soft, over so many seconds: no click, and a word that is left dies away."""
    a, b = min(int(rate * into), len(p) // 2), min(int(rate * out), len(p) // 2)
    p = p.copy()
    if a:
        p[:a] *= np.linspace(0.0, 1.0, a, dtype=p.dtype)
    if b:
        p[-b:] *= np.linspace(1.0, 0.0, b, dtype=p.dtype)
    return p


def breaths(said, spots):
    """Among the places without a mark, those where a long stretch is best parted (their numbers)."""
    out, start = set(), 0
    ends = [k for k, s in enumerate(spots) if s[2]] + [len(spots)]
    for k in ends:
        inside, a = spots[start:k], spots[start - 1][1] if start else 0
        b = spots[k][0] if k < len(spots) else len(said)
        while b - a > STRETCH:
            fit = [i for i, s in enumerate(inside, start) if 28 <= s[1] - a <= STRETCH + 25 and b - s[0] >= 22 and said[s[1]:].split(" ", 1)[0] in JOINS]
            if not fit:
                break
            best = min(fit, key=lambda i: abs(spots[i][1] - a - min(STRETCH - 10, (b - a) / 2)))
            out.add(best)
            a = spots[best][1]
        start = k + 1
    return out


def paced(np, audio, said, edges, rate, speed):
    """`audio` with the silences that belong into it. `edges[i]`: (from, to) of the sound said[i], in seconds.
    -> (audio, the places after which the voice ran on over the end of a sentence)."""
    step = int(rate * FRAME)
    db = loudness(np, audio, step)
    spots = places(said)
    pause_in = breaths(said, spots)
    marks = [-1] + [k for k, s in enumerate(spots) if s[2]] + [len(spots)]
    parts, at, ran_on, into = [], 0, [], 0.0
    for k, (a, b, mark) in enumerate(spots):
        lo, hi = int((edges[a][1] - 0.05) / FRAME), int((edges[b][0] + 0.05) / FRAME)
        if lo >= len(db):
            break
        if mark:
            i = marks.index(k)
            before = a + 1 - (spots[marks[i - 1]][1] if marks[i - 1] >= 0 else 0)
            after = (spots[marks[i + 1]][0] + 1 if marks[i + 1] < len(spots) else len(said)) - b
            want = rest(mark, before, after) / speed
        else:
            want = 0.13 / speed if k in pause_in else None
        gap = silence_at(db, lo, hi)
        long = (gap[1] - gap[0]) * FRAME if gap else 0.0
        if mark in END and mark and long < 0.05:
            ran_on.append(b)
        if want is None:
            if long <= CLOSED + 0.05:
                continue
            want = CLOSED - 0.02
        elif not mark and long >= CLOSED:
            continue                                    # (it breathes there already)
        gap = gap if long >= 0.015 else None
        if gap:
            a0, b0 = gap[0] * step, gap[1] * step
            # half of the silence that was there stays on either side: it is where the words fade
            keep = min(b0 - a0, int(want * rate))
            left = a0 + keep * 2 // 3
            right = b0 - (keep - keep * 2 // 3)
        else:
            window = db[max(0, lo):min(hi, len(db))]
            if not len(window):
                continue
            low, keep = max(0, lo) + int(window.argmin()), 0
            # (run together without a dip, as in "yes, I do": a short stop there would only stumble)
            if db[low] > DIP or want < 0.12:
                continue
            left = right = low * step + step // 2
        if left <= at or right >= len(audio):
            continue
        parts += [faded(np, audio[at:left], rate, into, 0.004 if gap else 0.022), np.zeros(max(0, int(want * rate) - keep), dtype=audio.dtype)]
        at, into = right, 0.004 if gap else 0.010
    parts.append(faded(np, audio[at:], rate, into, 0.0))
    return np.concatenate(parts), ran_on


def speak(np, make, said, rate, speed, trim):
    """The whole of `said` (sounds and marks). `make(said)`: its audio and the (from, to) of each of its sounds."""
    said = " ".join(said.split())
    todo, out = sentences(said), []
    while todo:
        now = todo.pop(0)
        audio, edges = make(now)
        if len(edges) == len(now):
            made, ran_on = paced(np, audio, now, edges, rate, speed)
            cuts = [0] + ran_on + [len(now)]
            if ran_on and len(cuts) > 2:
                # it didn't stop at the end of a sentence: each side is made anew, by itself
                todo[:0] = [now[a:b].strip() for a, b in zip(cuts, cuts[1:]) if now[a:b].strip()]
                continue
            audio = made
        out.append((now, trim(audio)))
    parts = []
    for k, (now, audio) in enumerate(out):
        parts.append(audio)
        if k + 1 < len(out):
            here, there = ([s for s in places(t) if s[2]] for t in (now, out[k + 1][0]))
            before = len(now) - (here[-1][1] if here else 0)
            after = there[0][0] if there else len(out[k + 1][0])
            mark = next((c for c in reversed(now) if c in END), ".")
            # (what is left at the ends of the two is quiet too)
            parts.append(np.zeros(int((rest(mark, before, after) / speed - 0.05) * rate), dtype=audio.dtype))
    return np.concatenate(parts) if parts else np.zeros(0, dtype="float32")
