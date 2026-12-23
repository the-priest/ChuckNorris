---
name: subtitles
description: Make, fix, translate and time subtitles for films, and burn them in or attach them. Use for SRT and VTT files, captions for social media, or subtitles that run too early or late.
license: MIT
metadata:
  title: Subtitles
  group: write
  credit: Chuck
  hint: SRT files, timing, captions
  files: "*.srt, *.vtt"
  when: subtitles/subtitle/captions/srt/vtt/closed captions + @make/add/late/early/translate/film/video/sync/out of sync/seconds/burn/fix/for, subtitles/subtitle/captions/srt/closed captions + translate/add/make/sync/out of sync/video/german/english/burn/create/too early/too late
---

# Subtitles

## Make them

```hear film.mp4``` with `save: film.srt` (and `language:`, if known). That is a draft. Then correct it:

- Names, terms, numbers: ask for the spelling or look it up. Listen again where the sentence makes no sense, at that minute.
- **Readable**: at most two lines of 42 characters (37 to 40 for phones); 1 to 7 seconds; at most 17 characters a second (children 13). If it's too fast, shorten the text, not the time.
- Break by sense: not between article and noun, not "Mr. / Miller".
- Comes with the voice (not before), stays up to half a second longer, ends at the cut; two frames of gap between two.
- Not every "um". Two people: a dash each. Song, sound for deaf people: `[door slams]`, `♪`, who is speaking when it isn't seen.

Format, strictly: number, `00:01:02,500 --> 00:01:05,000`, text, empty line; UTF-8. VTT begins with `WEBVTT` and has points instead of commas.

## They run wrong

First measure at the beginning **and** at the end:

- The same everywhere: shift: `ffmpeg -itsoffset 2 -i a.srt b.srt`, or in mpv with `z`/`Z` until it fits, then for good.
- Grows with time: another frame rate (25 against 23.976): stretch by the factor 25/23.976, or by two points in Subtitle Edit or Aegisub (`x' = a·x + b`).
- Jumps after a certain place: another cut of the film. Shift from there on, or look for the right file.
- By itself against the sound: `ffsubsync film.mkv -i in.srt -o out.srt`, or `alass`.
- Odd letters: the encoding (`iconv -f WINDOWS-1250 -t UTF-8` for Croatian, Polish, Czech; `1252` in the west, `1251` Cyrillic).

## Translate them

By sense and short: spoken language, one thought per title. Times stay, the same number in the same order. Read several together before you translate one: a sentence runs over three of them. Jokes and songs by effect. Keep a list of names and who says du or Sie to whom. Then a check by code: as many titles, times the same, none too long.

## Into the film

- **Beside it**: the same name (`film.en.srt`): every player finds it. Best.
- **In the file**, can be switched off: `ffmpeg -i film.mkv -i a.srt -map 0 -map 1 -c copy -c:s srt -metadata:s:s:0 language=eng out.mkv` (MP4: `-c:s mov_text`).
- **Burnt in**, for social media: `-vf "subtitles=a.srt:force_style='FontName=Inter,Fontsize=20,Outline=2,MarginV=60'"`. There short, large, in the middle third, in high contrast; most watch without sound.
- On the web: `<track kind="captions" srclang="en" src="a.vtt" default>`.

## Check

Watch at the start, middle, end, and three random places: pictures with the title from the film (`ffmpeg -ss`, ```look```). By code: overlaps, empty ones, negative times, over 42 characters, over 20 characters a second. Then somebody who speaks the language.

Subtitles for one's own films, for understanding, for learning: fine. Finished ones from the net belong to somebody; publishing them is another matter.
