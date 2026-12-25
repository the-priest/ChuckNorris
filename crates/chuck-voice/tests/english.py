"""english.py by itself: how some sentences are said (tests/english.rs runs this)."""
import os
import random
import sys

here = os.path.dirname(os.path.abspath(__file__))
src = os.path.join(here, "..", "src")
sys.path.insert(0, src)
sys.dont_write_bytecode = True
from english import English, numbered, nth, year  # noqa: E402

asked = []


def foreign(word):                                  # espeak-ng's part, for a word no dictionary has
    asked.append(word)
    return "ɡlˈɔ^ɪpə^ʊ"


def words(name):
    return os.path.join(src, "words", name)


say = English(words("american.z"), foreign, False, words("names.txt"))
WANT = [
    # letters are said one by one, the last one loudest
    ("BBC", "bˌibˌisˈi"), ("The CPU and the GPU", "ðə sˌipˌijˈu ænd ðə ʤˌipˌijˈu"), ("the US", "ðə jˌuˈɛs"), ("two PDFs", "tˈu pˌidˌiˈɛfs"[:-1] + "z"),
    ("NASA and the EU", "nˈæsə ænd ði ˌijˈu"), ("DO NOT TOUCH IT", None),
    # one spelling, two words
    ("I read the report and I will read it again.", "ˌI ɹˈɛd ðə ɹəpˈɔɹt ænd ˌI wɪl ɹˈid ɪt əɡˈɛn."),
    ("They live near a live wire.", "ðˌA lˈɪv nˌɪɹ ɐ lˈIv wˈIəɹ."),
    ("Please close the door, it is close to me.", None),
    ("They record a record.", None), ("Prices increase; the increase was small.", None),
    # numbers
    ("3.2% of 500", "θɹˈi pˈYnt tˈu pəɹsˈɛnt ʌv fˈIv hˈʌndɹəd"), ("in 1905", None),
    # an own name, one from the list, one nobody knows
    ("Cuphead", "kˈʌphˌɛd"), ("sudo", "sˈudu"), ("json", "ʤˈAsᵊn"), ("Glojpo", "ɡlˈYpO"),
    # many and past, of the word they come from: the sky and not a ski, a baby and not Babi, to bail and not a baile
    ("The skies and the babies", "ðə skˈIz ænd ðə bˈAbiz"), ("movies, ties, copies, cities", "mˈuviz, tˈIz, kˈɑpiz, sˈɪTiz"),
    ("She bailed out", "ʃˌi bˈAld ˈWt"), ("copied, tried, paused, seated", "kˈɑpid, tɹˈId, pˈɔzd, sˈiTᵻd"), ("Maria and Karen", "məɹˈiə ænd kˈɛɹən"),
    ("Resume the job. Send your resume. Press the resume button.", "ɹəzˈum ðə ʤˈɑb. sˈɛnd jʊɹ ɹˈɛzəmˌA. pɹˈɛs ðə ɹəzˈum bˈʌtn."),
    ("me@home", "mˌi æt hˈOm"), ("", ""), ("…", "…"), ("?!", "?!"), ("“Yes,” they said.", None),
]
bad = 0
for text, want in WANT:
    got = say(text)
    if want is not None and got != want:
        bad += 1
        print(f"{text!r}: {got} instead of {want}")
# the same word both ways in one sentence
for text, a, b in [("Please close the door, it is close to me.", "klˈOz", "klˈOs"), ("They record a record.", "ɹəkˈɔɹd", "ɹˈɛkəɹd"),
                   ("Prices increase; the increase was small.", "ɪnkɹˈis", "ˈɪnkɹˌis"), ("I object to that object.", "əbʤˈɛkt", "ˈɑbʤəkt")]:
    got = say(text)
    if a not in got or b not in got or got.index(a) > got.rindex(b):
        bad += 1
        print(f"{text!r}: {got}, wanted {a} and then {b}")
for got, want in [(numbered(1234), "one thousand two hundred thirty four"), (nth(22), "twenty second"), (nth(30), "thirtieth"),
                  (year(1905), "nineteen oh five"), (year(2008), "two thousand eight"), (year(2026), "twenty twenty six"), (year(1900), "nineteen hundred")]:
    if got != want:
        bad += 1
        print(f"{got} instead of {want}")
if asked != ["Glojpo"]:
    bad += 1
    print("asked espeak-ng for", asked)
# a British voice has words of its own
british = English(words("british.z"), foreign, True, words("names.txt"))
if "Q" not in british("Go home, GitHub and Cuphead.") or "O" in british("Go home, GitHub and Cuphead."):
    bad += 1
    print("british:", british("Go home, GitHub and Cuphead."))
# only sounds Kokoro knows, whatever comes in
KNOWN = set(" ;:,.!?—…()“”ˈˌː" "AIOQWYTaiuæɑɒɔəɛɜɪʊʌᵻᵊɐbdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ")
LINES = open(os.path.join(src, "clean.rs"), encoding="utf-8").read().splitlines()[::3]
for s in (say, british):
    odd = {}
    for line in LINES:
        for c in set(s(line)) - KNOWN:
            odd.setdefault(c, line)
    if odd:
        bad += 1
        print("sounds it was never taught:", odd)
# a voice of ours may be lower, and a Texan
from kokoro_server import drawl, ways  # noqa: E402
for spec, want in (("af_heart", ("af_heart", 1.0, False)), ("am_onyx:0.6,am_michael:0.4@0.92 drawl", ("am_onyx:0.6,am_michael:0.4", 0.92, True)),
                   ("am_puck@0.1", ("am_puck", 0.7, False)), ("am_puck@low", ("am_puck", 1.0, False))):
    if ways(spec) != want:
        bad += 1
        print(spec, ways(spec), "and not", want)
for line, want in (("My time.", "mˌaː tˈaːm."), ("Bring nothing!", "bɹˈɪŋ nˈʌθɪn!"), ("Right, ten.", "ɹˈIt, tˈɪn.")):
    if drawl(say(line)) != want:
        bad += 1
        print("a Texan says", line, drawl(say(line)), "and not", want)
if any(set(drawl(say(line))) - KNOWN for line in LINES):
    bad += 1
    print("a Texan's sounds it was never taught")
# and it falls over nothing: whatever is written, something is said
dice = random.Random(7)
BITS = ["0", "1", "5", "12", "007", "1990", "3.5", ".", ",", "'", "s", "th", "st", "nd", "p", "x", "K", "B", "GB", "e", "-", "–", "−", "/", ":", "%", "$", "€", "°", "#", "@", "&", "+", "=", "_", "(", ")", "’",
        "a", "I", "USB", "iPhone", "http", "error", "May", "ß", "é", "Ž", "日本", "٣", "²", "½", "№", "\u200b", "\u0301", "😀", "\\", "`", "*", " ", " ", " "]
for _ in range(6000):
    line = "".join(dice.choice(BITS) for _ in range(dice.randint(1, 9)))
    try:
        say(line)
    except Exception as e:
        bad += 1
        print(f"it fell over {line!r}: {type(e).__name__}: {e}")
        if bad > 12:
            break
sys.exit(1 if bad else 0)
