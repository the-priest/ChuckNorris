"""english.py — how an English text is said, in the sounds Kokoro was taught.

Kokoro learned from Misaki's alphabet ("day" is dˈA, "go" ɡˈO), not from
espeak-ng's ("dˈeɪ", "ɡˈoʊ"): given the wrong one it sounds like a foreigner.
The words come from Misaki's own dictionaries (Apache-2.0, github.com/hexgrad/
misaki), in words/*.z, with some names of the computer world in names.txt; a
word that isn't in them is spelled by espeak-ng and rewritten. Which of two ways a word is said ("I read it", "to read it"; "a
record", "to record") is told by the words around it.
"""
import re
import unicodedata
import zlib

STRESS, SECOND = "ˈ", "ˌ"
VOWELS = frozenset("AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻɐ")
SOUNDS = VOWELS | frozenset("bdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ")
LONG = frozenset("AIOQWYʤʧ")
STOPS = frozenset(";:,.!?—…")
TAUS = frozenset("AIOWYiuæɑəɛɪɹʊʌ")
SIGNS = {"%": "percent", "&": "and", "+": "plus", "@": "at", "=": "equals", "°": "degrees", "×": "times", "÷": "divided by", "≈": "about",
         "±": "plus or minus", "≤": "at most", "≥": "at least", "<": "less than", ">": "greater than", "#": "number", "$": "dollars",
         "£": "pounds", "€": "euros", "~": "about", "½": "a half", "¼": "a quarter", "²": "squared", "³": "cubed", "√": "square root of"}

W = lambda s: frozenset(s.split())             # noqa: E731
THE = W("the a an this these those my your his her its our their some any no every each another either both whose which more most less few "
        "several many all one two three four five six seven eight nine ten first last next new old same other own such")
OF = W("of in on at for with by from into about over under after before between through during without per via as like against within behind "
       "since until towards across among inside outside beyond than")
CAN = W("will would can could should may might must shall do does did don't doesn't didn't can't cannot won't wouldn't couldn't shouldn't "
        "let's please i'll you'll he'll she'll it'll we'll they'll i'd you'd he'd she'd we'd they'd never also always just then only "
        "really even still actually usually often sometimes simply")
WHO = W("i you we they he she it who people")
HAVE = W("have has had having i've you've we've they've he's she's it's haven't hasn't hadn't already")
BE = W("is are was were be been being am i'm you're we're they're isn't aren't wasn't weren't get gets got getting 's that's there's")
PAST = W("was were did didn't had yesterday ago last found made said went told saw thought gave took came got knew wrote ran began left "
         "earlier once")
AFTER_VERB = THE - W("more most less own such") | W("it them him her me us you that what how why whether into up down out off back again everything something anything")
ENDINGS = ("ly",)


def verb_or_noun(b2, b1, word, n1, n2):
    """'VERB', 'NOUN', 'ADJ' or None: which it is, by its neighbours (lower case, None: nothing, or a mark)."""
    many = word.endswith("s") and not word.endswith("ss")
    if b1 == "to":
        return "NOUN" if many or b2 in ("access", "according", "due", "thanks", "compared", "similar", "related", "subject", "close", "next") else "VERB"
    if b1 in ("not", "to", "and", "or", "but") and b2 in CAN | {"to"}:
        return "VERB"
    if b1 in CAN or b1 in WHO:
        return "VERB"
    if b1 in THE or b1 in OF or b1 is not None and b1.endswith("'s") and b1 not in HAVE | BE:
        return "NOUN"
    if b1 in BE or b1 in HAVE:
        return "ADJ"
    if n1 in AFTER_VERB and b2 not in THE and n1 not in ("that", "up", "out", "back", "down", "off") or n1 in ("to",) and b1 is None:
        return "VERB"
    if n1 == "of" or b1 is not None and n1 in BE | OF | CAN | {"and", "or", "has", "have", "had"}:
        return "VERB" if b1 and b1.endswith("s") and not many and not b1.endswith("ss") else "NOUN"
    if b1 is None:
        return None
    if not many and b1.endswith("s") and not b1.endswith(("ss", "us", "'s")):
        return "VERB"                                     # prices increase
    return "NOUN"


def numbered(n):
    """1234 -> one thousand two hundred thirty four"""
    ones = ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen "
            "nineteen").split()
    tens = "twenty thirty forty fifty sixty seventy eighty ninety".split()
    if n < 20:
        return ones[n]
    if n < 100:
        return tens[n // 10 - 2] + (" " + ones[n % 10] if n % 10 else "")
    if n < 1000:
        return ones[n // 100] + " hundred" + (" " + numbered(n % 100) if n % 100 else "")
    for size, name in ((10 ** 12, "trillion"), (10 ** 9, "billion"), (10 ** 6, "million"), (1000, "thousand")):
        if n >= size:
            return numbered(n // size) + " " + name + (" " + numbered(n % size) if n % size else "")


def nth(n):
    odd = {"one": "first", "two": "second", "three": "third", "five": "fifth", "eight": "eighth", "nine": "ninth", "twelve": "twelfth"}
    head, _, last = numbered(n).rpartition(" ")
    last = odd.get(last) or (last[:-1] + "ieth" if last.endswith("y") else last + "th")
    return (head + " " + last).strip()


def year(n):
    """2026 -> twenty twenty six, 1905 -> nineteen oh five, 2008 -> two thousand eight"""
    a, b = divmod(n, 100)
    if b == 0:
        return numbered(n) if a % 10 == 0 else numbered(a) + " hundred"
    if 2000 <= n < 2010:
        return numbered(n)
    return numbered(a) + (" oh " if b < 10 else " ") + numbered(b)


MONTHS = W("january february march april may june july august september october november december")


def number(t, before, after):
    """A number as words."""
    m = re.match(r"^(\d[\d,]*)(st|nd|rd|th)$", t)
    if m:
        return nth(int(m[1].replace(",", "")))
    m = re.match(r"^(\d[\d,]*)'?s$", t)
    if m:
        w = year(int(m[1])) if len(m[1]) == 4 else numbered(int(m[1].replace(",", "")))
        return w[:-1] + "ies" if w.endswith("y") else w + "s"
    m = re.match(r"^(\d[\d,]*\.\d+)('?s|st|nd|rd|th)$", t)
    if m:                                                   # 0.6s is a time; .5th is no word at all
        return number(m[1], before, after) + (" seconds" if m[2] == "s" else "")
    whole, _, rest = t.partition(".")
    plain = whole.replace(",", "") or "0"
    if rest:
        return numbered(int(plain)) + " point " + " ".join(numbered(int(d)) for d in rest)
    if len(plain) > 1 and plain[0] == "0" or len(plain) > 12 or len(plain) > 6 and "," not in whole:
        return " ".join(numbered(int(d)) for d in plain)
    n = int(plain)
    if before in ("http", "error", "code", "status") and 100 < n < 600 and n % 100:
        return numbered(n // 100) + (" oh " if n % 100 < 10 else " ") + numbered(n % 100)
    if before in MONTHS and 0 < n < 32:
        return nth(n)
    if len(plain) == 4 and "," not in whole and 1100 <= n < 2100:
        return year(n)
    return numbered(n)


def restress(ps, how):
    """Misaki's rule for how heavy a word is said."""
    def put(mark, ps):
        i = next((i for i, c in enumerate(ps) if c in VOWELS), None)
        return ps if i is None else ps[:i] + mark + ps[i:]
    if how is None or not ps:
        return ps
    plain = STRESS not in ps and SECOND not in ps
    if how in (0, -0.5) and STRESS in ps:
        return ps.replace(SECOND, "").replace(STRESS, SECOND)
    if how in (0, 0.5) and plain:
        return put(SECOND, ps)
    if how >= 1 and STRESS not in ps and SECOND in ps:
        return ps.replace(SECOND, STRESS)
    if how > 1 and plain:
        return put(STRESS, ps)
    return ps


class Words:
    """A dictionary kept as one packed text (a few megabytes, not a hundred): found by halving."""

    def __init__(self, path):
        with open(path, "rb") as fh:
            self.all = zlib.decompress(fh.read())
        self.seen = {}

    def get(self, word):
        if word in self.seen:
            return self.seen[word]
        want, a, b, found = word.encode() + b"\t", 0, len(self.all), None
        while a < b:
            mid = self.all.rfind(b"\n", a, (a + b) // 2) + 1 or a
            end = self.all.find(b"\n", mid)
            end = len(self.all) if end < 0 else end
            line = self.all[mid:end]
            if line.startswith(want):
                first, *more = line[len(want):].decode().split("\t")
                found = {"": first, **dict(m.split("=", 1) for m in more)}
                break
            if line < want:
                a = end + 1
            else:
                b = mid
        self.seen[word] = found
        return found


class English:
    def __init__(self, path, foreign, british=False, names=None):
        """`foreign(word)`: the sounds espeak-ng gives, with ^ between two that are one."""
        self.words, self.foreign, self.british, self.names = Words(path), foreign, british, {}
        with open(names, encoding="utf-8") if names else () as fh:
            for line in fh:
                w, tab, ps = line.rstrip("\n").partition("\t")
                if tab:
                    self.names[w] = ps.replace("O", "Q").replace("ɾ", "t") if british else ps

    # -- one word --

    def entry(self, word):
        """What the dictionary has for it; "Report" and "report" are one word there."""
        name = self.names.get(word) or self.names.get(word.lower())
        if name:
            return {"": name}
        d = self.words.get(word)
        if d and word in ("resume", "resumes"):
            return {**d, "NOUN": "ɹˈɛzəmˌA" + "z" * word.endswith("s")}          # (send it yours)
        if d is None and len(word) > 1:
            other = word.capitalize() if word == word.lower() else word.lower() if word == word.capitalize() else None
            d = self.words.get(other) if other else None
        return d

    def letters(self, word):
        """B B C: the last one is the loudest."""
        ps = [(self.words.get(c.upper()) or {}).get("") for c in word if c.isalpha()]
        if not ps or None in ps:
            return None
        a, _, b = restress("".join(ps), 0).rpartition(SECOND)
        return a + STRESS + b if b else a

    def known(self, word, kind):
        d = self.entry(word)
        if d is None:
            return None
        return d.get(kind) or (d.get("VERB") if kind in ("VBD", "VBN") else None) or d[""]

    def ended(self, word, kind):
        """A known word with -s, -ed or -ing."""
        for end, cuts in (("s", ((1, ""), (3, "y"), (2, ""))), ("ed", ((1, ""), (3, "y"), (2, ""), (3, ""))), ("ing", ((3, ""), (3, "e"), (4, "")))):
            if not word.endswith(end) or word.endswith(("ss", "eed")) or len(word) < 4:
                continue
            if end == "ed" and re.search("[aeiou]{2}[^aeiou]ed$", word):
                cuts = cuts[::-1]                       # (bailed out: of bail, not of baile)
            for n, more in cuts:
                if end == "s" and n == 2 and not word.endswith(("es", "'s")) or more == "y" and not word.endswith(("ies", "ied")):
                    continue                            # (skies are of the sky, not of a ski)
                if (end, n, more) in (("ed", 3, ""), ("ing", 4, "")) and word[-n - 1:-n] != word[-n:-n + 1]:
                    continue
                ps = self.known(word[:-n] + more, kind)
                if ps is None:
                    continue
                last = ps[-1]
                if end == "s":
                    return ps + ("s" if last in "ptkfθ" else ("ɪz" if self.british else "ᵻz") if last in "szʃʒʧʤ" else "z")
                soft = last == "t" and not self.british and len(ps) > 1 and ps[-2] in TAUS
                if end == "ed":
                    if last == "d" or last == "t":
                        return (ps[:-1] + "ɾ" if soft else ps) + ("ɪd" if self.british else "ᵻd")
                    return ps + ("t" if last in "pkfθʃsʧ" else "d")
                return (ps[:-1] + "ɾ" if soft else ps) + "ɪŋ"
        return None

    def spelled(self, word):
        """By espeak-ng, in Misaki's letters."""
        ps = self.foreign(word)
        for a, b in (("ʔˌn\u0329", "ʔn"), ("ʔn\u0329", "ʔn"), ("a^ɪ", "I"), ("a^ʊ", "W"), ("d^ʒ", "ʤ"), ("e^ɪ", "A"), ("t^ʃ", "ʧ"), ("ɔ^ɪ", "Y"),
                     ("ə^l", "ᵊl"), ("ʲo", "jo"), ("ʲə", "jə"), ("ʲ", ""), ("e^ə", "ɛː" if self.british else "ɛə"), ("ə^ʊ", "Q" if self.british else "O"), ("o^ʊ", "O"),
                     ("e", "A"), ("ɚ", "əɹ"), ("r", "ɹ"), ("x", "k"), ("ç", "k"), ("ɐ", "ə"), ("ɬ", "l"), ("\u0303", "")):
            ps = ps.replace(a, b)
        ps = re.sub("(\\S)\u0329", "ᵊ\\1", ps).replace("\u0329", "")
        if self.british:
            ps = ps.replace("iə", "ɪə")
        else:
            ps = ps.replace("ɜːɹ", "ɜɹ").replace("ɜː", "ɜɹ").replace("ɪə", "iə").replace("ː", "")
        return re.sub(r"\([^)]*\)", "", ps.replace("o", "ɔ").replace("^", "").replace("ʔ", "t").replace("-", "")).strip()

    def said(self, w, kind, vowel, near, loud=False):
        """One word. `vowel`: the next sound is one (None: nothing follows); `near`: the words around it; `loud`: a
        whole line is written LIKE THIS."""
        b2, b1, n1, n2 = near
        low = w.lower()
        heavy = None if w == low else 2 if w == w.upper() and len(w) > 1 else 0.5
        if low == "a":
            return "ɐ" if w == "a" or b1 is None and n1 else STRESS + "A"
        if low == "an" and w != "AN":
            return "ɐn"
        if w == "I":
            return SECOND + "I"
        if low == "am" and w != "AM":
            return "æm" if vowel is None else "ɐm"
        if low == "to" and w != "TO":
            return self.known("to", "") if vowel is None else "tʊ" if vowel else "tə"
        if low == "the" and w != "THE":
            return "ði" if vowel else "ðə"
        if low == "in" and w != "IN":
            return (STRESS if vowel is None else "") + "ɪn"
        if low == "used":
            return (self.entry("used") or {}).get("VBD" if n1 == "to" and b1 not in BE else "") or None
        if w == w.upper() and len(w) > 1 and w.isalpha():
            # written large: in the dictionary as it stands (NASA), letters (BBC), or a word that is shouted
            if w in self.names or low in self.names:
                return self.names.get(w) or self.names[low]
            d = self.words.get(w)
            if d and (d.get("NOUN") != "" or loud):
                return restress(d[""], heavy)
            if d:
                return self.letters(w)                     # the US, IT, an ID
            plain = self.words.get(low)
            if plain and (len(w) > 4 or loud or low in SHOUTED):
                return restress(self.known(low, kind), heavy)
            if len(w) <= 5 or not re.search("[AEIOUY]", w):
                return self.letters(w) or self.known(low, kind)
            return self.known(low, kind) or self.ended(low, kind) or self.spelled(w.capitalize())
        d = self.entry(w)
        if d:
            return restress(d["None"] if vowel is None and "None" in d else self.known(w, kind), heavy)
        ps = self.ended(w, kind) or (self.ended(low, kind) if w != low else None)
        if ps:
            return restress(ps, heavy)
        if w.endswith("'s") and len(w) > 3:
            ps = self.said(w[:-2], kind, True, near)
            return ps + ("s" if ps[-1:] in "ptkfθ" else "ᵻz" if ps[-1:] in "szʃʒʧʤ" else "z") if ps else None
        if w.endswith("s'"):
            return self.said(w[:-1], kind, vowel, near)
        if len(w) == 1 and w.isalpha():
            return self.letters(w)
        if w.endswith("s") and w[:-1].isupper() and len(w) > 2:
            return (self.said(w[:-1], kind, vowel, near) or "") + "z"        # PDFs, URLs
        return None

    # -- a word made of several --

    def token(self, t, kind, vowel, near, loud=False):
        b1 = near[1]
        if t in SIGNS:
            return " ".join(filter(None, (self.said(w, "", True, (None,) * 4) for w in SIGNS[t].split())))
        if t in self.names or t.lower() in self.names:
            return self.names.get(t) or self.names[t.lower()]
        if re.match(r"^\d{3,4}[pi]$", t):                   # a picture's size: 1080p, ten eighty p
            return self.phrase(f"{numbered(int(t[:-3]))} {numbered(int(t[-3:-1]))} {t[-1].upper()}")
        if re.match(r"^\d[\d,]*(\.\d+)?('?s|st|nd|rd|th)?$", t):
            return self.phrase(number(t, b1, near[2]))
        whole = self.said(t, kind, vowel, near, loud) if re.match(r"^[^\W\d_]+(?:'[^\W\d_]+)*'?(?:-[^\W\d_]+)*$", t) else None
        if whole:
            return whole
        parts = re.findall(r"\d[\d,]*(?:\.\d+)?|[^\W\d_]*?[a-z](?=[A-Z])|[A-Z]+(?=[A-Z][a-z])|[^\W\d_]+(?:'[^\W\d_]+)*|[%&+@=°#]", t)
        if len(parts) < 2:
            return self.spelled(t)
        said = [self.token(p, "", True, (None, None, "x", None)) if p != t else self.spelled(p) for p in parts]
        said = [s for s in said if s]
        if any(p[0].isdigit() for p in parts):
            return " ".join(said)
        # (as one word: only one of its parts is said loudest)
        if len(said) == 2 and len(parts[0]) == 1:
            said[1] = restress(said[1], -0.5)
        elif sum(STRESS in s for s in said) > (len(said) + 1) // 2:
            for i in sorted(range(len(said)), key=lambda i: (STRESS in said[i], sum(2 if c in LONG else 1 for c in said[i]), i))[:len(said) // 2]:
                said[i] = restress(said[i], -0.5)
        return "".join(said)

    def phrase(self, words):
        w = words.split()
        return " ".join(filter(None, (self.said(x, "", True, (None, None, "x", None)) or self.spelled(x) for x in w)))

    # -- a text --

    def __call__(self, text):
        text = unicodedata.normalize("NFKC", re.sub("[²³½¼]", lambda m: f" {m[0]} ", text)) if not text.isascii() else text
        text = re.sub("[‘’ʼ`´]", "'", re.sub(r"\.{3,}", "…", text)).replace("--", "—").replace("–", "—").replace("«", "“").replace("»", "”")
        text = re.sub(r'(^|[\s(\[—])"', "\\1“", text).replace('"', "”").replace("[", "(").replace("]", ")")
        toks = re.findall(r"\s+|\d[\d,]*\d(?:\.\d+)?(?:'?s|st|nd|rd|th)?(?![\w'-])|\d(?:\.\d+)?(?:'?s|st|nd|rd|th)?(?![\w'-])"
                          r"|\w+(?:[.'-]?\w+)*'?|[^\w\s]", text)
        # the words around each: a mark parts them
        words = [None if not (t[0].isalnum() or t[0] in SIGNS) else t for t in toks if not t.isspace()]
        lows = [w.lower() if w else None for w in words]
        shout = [bool(w and len(w) > 1 and w.isalpha() and w.isupper() and not self.words.get(w) and self.words.get(w.lower())) for w in words]
        past = any(w in PAST or w and w.endswith("ed") and len(w) > 4 for w in lows)
        out, vowel, k, touching = [], None, len(words), False
        for t in reversed(toks):
            if t.isspace():
                out.append(" ")
                touching = False
                continue
            k -= 1
            if words[k] is None:
                ps = t if t in STOPS or t in "()“”" else ""
            else:
                near = (lows[k - 2] if k > 1 and lows[k - 1] else None, lows[k - 1] if k else None,
                        lows[k + 1] if k + 1 < len(lows) else None, lows[k + 2] if k + 2 < len(lows) and lows[k + 1] else None)
                kind = self.kind(lows[k], near, past)
                ps = self.token(t, kind, vowel, near, shout[k - 1] and k > 0 or shout[k + 1:k + 2] == [True]) or ""
            if words[k] and touching:                      # 3.2% and me@home: the parts are words of their own
                out.append(" ")
            touching = words[k] is not None
            for c in ps:
                if c in STOPS or c in SOUNDS:
                    vowel = None if c in STOPS else c in VOWELS
                    break
            out.append(ps)
        said = re.sub(r"\s+", " ", "".join(reversed(out))).strip()
        return re.sub(r" (?=[;:,.!?…)”])", "", said).replace("ɾ", "t" if self.british else "T").replace("ʔ", "t")

    def kind(self, w, near, past):
        d = self.entry(w)
        if d is None or len(d) == 1:
            stem = w[:-3] if w.endswith("ing") else w[:-2] if w.endswith("ed") else None
            return "VERB" if stem else ""
        b2, b1, n1, n2 = near
        if w == "that":
            if n1 is None or b1 in OF | W("to do does did done all just even or like not") and (b2, b1) != ("so", "in"):
                return "DT"
            return "DT" if b1 is None and (n1 in BE | CAN | HAVE or re.search("[^s]s$|ed$", n1)) else ""
        if w in ("read", "reread"):
            if b1 in ("to", "and", None) and not (b1 == "and" and past) or b1 in CAN | THE or n1 in ("only", "me") or b1 == "not":
                return ""
            return "VBD" if b1 in HAVE | BE | W("i we he she") or past else ""
        if w in ("live", "lives"):
            if b1 in WHO or b1 in CAN or b1 == "to" or n1 is None and b1 and re.search("[^s]s$", b1) and b1 not in BE | THE or n1 in ("in", "with", "near", "here", "there", "alone", "together") and b1 not in THE and b1 not in BE:
                return "VERB"
            return ""
        if w == "wound":
            return "VBD" if n1 in ("up", "down") else ""
        if w in ("close", "closer"):
            return "" if n1 in ("to", "enough", "by", "together", "as", "at") and b1 not in CAN | {"to"} or b1 in BE | W("very too so as how") or n1 is None and b1 not in CAN | {"to"} \
                else "VERB" if verb_or_noun(b2, b1, w, n1, n2) == "VERB" or n1 in AFTER_VERB else "NOUN" if n1 in ("of",) else ""
        if w in ("minute", "bass", "invalid") or w == "bow" and b1 != "to":
            return ""
        if w == "content":
            return "" if n1 in ("with", "to", None) and b1 not in THE | OF else "NOUN"
        kind = verb_or_noun(b2, b1, w, n1, n2)
        if w == "resume":
            return "NOUN" if kind == "NOUN" and (n1 is None or n1 in OF | BE | HAVE | CAN | {"and", "or"}) else ""       # (the resume button)
        if kind is None:
            return "VERB" if n1 in AFTER_VERB else "ADJ" if "ADJ" in d else "NOUN"
        if kind == "NOUN" and "ADJ" in d and "NOUN" not in d or kind == "NOUN" and "ADJ" in d and n1 is not None and n1 not in OF | BE | HAVE | CAN | {"and", "or", "to", "that"}:
            return "ADJ"
        return kind


SHOUTED = W("not no and or the to all only never always must do don't stop now yes ok warning note very more less before after this that your you are is it in "
            "on off new error every any but if done")
