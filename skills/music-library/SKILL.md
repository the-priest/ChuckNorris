---
name: music-library
description: "Put a music collection in order: rip CDs, right names and covers, formats, play it all over the house and on the phone. Use for messy music files, tagging, FLAC and Navidrome."
license: MIT
metadata:
  title: Music collection
  group: computer
  credit: Chuck
  when: "flac/mp3 tags/music tags/id3/musicbrainz/picard/navidrome/beets/jellyfin music/lidarr/music library/music collection, rip + cd/cds/vinyl/records, music/songs/albums/mp3 + organize/organise/sort/rename/tag/covers/album art/unknown artist, album covers/album cover/album art/cover art + mp3/flac/music/files/songs/missing, album covers/album cover/covers + into/in/to/for + mp3/mp3s/flac/music files/songs"
---

# A music collection

Copy first, then work on the copy. A program that "tidies" 20,000 files does so wrongly in 500.

## From CD

`abcde`, *Whipper* or *fre:ac* into **FLAC** (nothing lost, everything else can be made from it later). Exact mode, read offset of the drive, compared with AccurateRip. For your own use from your own discs.

Records and cassettes: into the line input, 48 kHz/24 bit, peak at −6, in Audacity cut at the pauses, hiss off *a little*. ```skill sound``` when nothing arrives.

## Names

1. **MusicBrainz Picard**: put in *whole albums*, "Look up", then "Scan" (listens to it) for the rest. Look at each album before saving: right edition, all pieces green?
2. Many thousands and somebody who likes commands: `beet import` (asks when unsure, `-t` is careful; `beet import -p` only shows).
3. Fields that count: *album artist* (else samplers fall into forty albums), track **and** disc number, year, cover as one 1000 × 1000 JPG in it and as `cover.jpg`.
4. Folders: `Album artist/Year - Album/01 Title.flac`.

Classical: composer, work and movement in the title; the performers as artist. Best its own folder.

`???` or `Ã¼` in names: written in another alphabet long ago: `mid3iconv -e CP1250 *.mp3` (Central Europe; CP1251 Cyrillic, SHIFT-JIS Japan), on a copy.

## Formats

FLAC to keep, **Opus 128** or MP3 V0 for the phone: `ffmpeg -i a.flac -c:a libopus -b:a 128k a.opus`. From one lossy one into another gets worse each time; from MP3 to FLAC gets bigger, not better. All the same loudness: `rsgain easy folder` (changes only a note in it).

## Play

- On the PC: Strawberry, Elisa, Lollypop, `mpd` + `ncmpcpp`.
- Everywhere: **Navidrome** (small; apps for phones speak "Subsonic") or Jellyfin, at home on a server, from outside by ```skill vpn```.
- On the phone without a net: copy by cable or with Syncthing.

Doubles: compare by sound (`czkawka` › Music, `beet duplicates`), keep FLAC before MP3, the complete album before single pieces. Playlists as `.m3u8` with relative paths survive moving.

Then it goes into the backup: weeks of work.
