---
name: mobile-app
description: Build an app for Android or iPhone, choose between Flutter, React Native, native or a web app, and get it into the stores. Use for mobile apps, emulators, signing and store rules.
license: MIT
metadata:
  title: Phone apps
  group: code
  credit: Chuck
  hint: Android, iOS, Flutter, app stores
  files: pubspec.yaml, androidmanifest.xml
  when: android app/ios app/iphone app/mobile app/phone app/flutter/react native/expo/android studio/jetpack compose/swiftui/xcode/play store/app store/apk + @make/for/get my app/into/publish/@broken/upload/emulator/sign, app + for my phone/play store/app store
---

# Phone apps

## Does it have to be an app?

A **web app that can be installed** (PWA: manifest, service worker, HTTPS) covers lists, bookings, notes, calculators, works on both systems, needs no store and no fee, and is there today. Notifications work too (on the iPhone only once it's on the home screen). Real reasons for an app: Bluetooth, work in the background, widgets, heavy camera use, being found in the store.

Then: **Flutter** or **React Native with Expo** for both systems; Kotlin with Compose for Android only; Swift for Apple only. Whoever knows React takes Expo. **For the iPhone it takes a Mac or a build service** (EAS, Codemagic) and 99 dollars a year: say so before anything is built.

## Build

1. The three screens that matter, as a sketch, and what the first ten seconds feel like.
2. One path all the way through on a **real phone** by the first evening. The emulator lies about speed, thumb and keyboard.
3. Android on Linux: `sdkmanager`, `emulator -accel-check` (`/dev/kvm`), `adb devices`. `flutter doctor` or `npx expo-doctor` say what is missing. With the phone connected: ```devices```, ```screen @phone``` to see and use it.

What makes it feel like an app:

- Targets of 48 dp, reachable with the thumb; room for notch and gesture bar; the keyboard doesn't cover the field; back gesture works everywhere.
- **Without a network**: show what is there, note what is to be sent, send it later. Tunnel, lift, basement are normal.
- Every list has four states: loading, empty (with what to do), error (with try again), full.
- Text size of the system, dark mode, screen reader, long German words.
- Rights only at the moment they're needed, with a reason, and it works on when they say no.
- It gets killed in the background any time: save what was typed.
- Lists by the hundred: lazy (`ListView.builder`, `FlatList`), pictures in the right size.

Keys in an app are public: secrets stay on the server. Sign-in tokens in Keystore or Keychain, not in preferences.

## Into the store

- **Signing key**: whoever loses it is locked out. Two copies in two places, never in git. Play App Signing on.
- Android: `.aab`, current target SDK (the Play Console names the minimum), 25 dollars once; new private accounts need a test with a dozen testers over two weeks: plan it in.
- Both: privacy page, what data is collected (truthfully, also by built-in libraries), deleting the account inside the app if it can be created there, screenshots, age rating, a test login for the reviewers. Digital goods go through the store's own payment, with its share.
- Common refusals: crashes at review, only a wrapped web page, asks for rights without need, "coming soon".
- Roll out in steps (5 %, 20 %, all), watch crashes. Outside the store: F-Droid for open projects, or the `.apk` directly.

Number and name of the package are fixed for ever with the first upload: choose with care. Rules change every few months: look at the store's page before you promise a date.
