---
name: game-release
description: "Get a finished game to players: builds for each system, itch.io and Steam pages, trailer, screenshots, demo, price and launch day. Use when a game is to be published, uploaded or sold."
license: MIT
metadata:
  title: Bring a game out
  group: code
  credit: Chuck
  when: "itch.io/itch/steamworks/steam page/steam direct/steam capsule/steam next fest, publish/release/upload/sell/bring out/launch/put + my game/our game/the game/a game/indie game, game + trailer/store page/wishlist/wishlists/press kit, my game + on steam/on itch/to steam/to itch, on steam with my game/get on steam"
---

# Bringing a game out

A small game on itch.io this week teaches more than a big one on Steam in two years. itch.io costs nothing and is up in an hour; Steam takes about 100 $ for each game and weeks of lead time.

## The build

- From a clean copy of the project, with a version number that is shown in the menu.
- Linux and Windows at least; web (HTML5) brings by far the most players on itch.io. Keep the web build small, sound only after the first click, saves in the browser's storage.
- **Start it where nothing of yours is**: another user, another PC, a virtual machine. Path with a space and an umlaut in it. ```try start``` the exported file.
- Settings that people expect: volume, full screen, keys that can be changed, and quitting.
- Licences: ```CREDITS``` for fonts, sounds, pictures and the engine.

## The page

In this order one decides: **capsule** (small picture with the name: readable at 120 dots?), first screenshot, first five seconds of the trailer, first sentence.

- First sentence: what do I do, and what is special? "Run a lighthouse on a planet without a sea." No "In a world where…".
- Five to eight screenshots of real play, each showing something else, none of the menu.
- Trailer 30 to 60 s: play from the first second, logo last. Film it with ```screen record```, cut: ```skill video-editing```.
- Tags like those of similar games that sell. Say honestly how long it is, which languages, which controller.

## Steam, in time

1. Account and tax forms (days), page up as early as there are good pictures: months before.
2. Wishlists are what counts. A demo, a festival (Next Fest, once for each game), short clips regularly.
3. The build is checked: hand it in two weeks before at least. The page has to be up two weeks, too.
4. Price: look at five like it, of the same length. A 10 % launch discount is usual.

`steamcmd` and `butcher` (itch: `butler push build/linux name/game:linux`) upload from the command line, also from ```skill ci-cd```.

## The day

Not on the day of something huge. Afternoon in Europe, morning in America. Be there: answer every comment, first patch within hours for what stops people playing. A press kit (text, pictures, trailer, contact) beside it; write to ten people who play *such* games, one by one, with a key, not a hundred.

Afterwards: read refunds and bad reviews for the one thing they share. One update in the first two weeks. Then a note for yourself what you'd do differently.

Accounts, payments and the last "publish" button are the user's. Prepare everything up to it.
