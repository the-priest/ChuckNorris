---
name: localize
description: "Make an app or site speak several languages properly: texts out of the code, plurals, dates, layout, and translating well. Use for i18n, locale files and translating software."
license: MIT
metadata:
  title: Software in several languages
  group: code
  credit: Chuck
  hint: i18n, translating an app
  files: "*.po, *.pot, *.arb, *.xliff"
  when: localize/localise/i18n/l10n/multilingual/internationalize/internationalise/locale files/translation files/po files, app/website/site/software/ui/game/interface/program + translate/into german/into french/into spanish/in several languages/multiple languages/other languages/second language/both languages + translate/into/in/languages/make/support, app/site/website/shop/page/game/program/documentation + in french/in german/in spanish/in english/in italian/in other languages/in several languages/in two languages/multilingual/languages, strings/texts + translated/translate/extract/translation/languages/i18n
---

# Software in several languages

## Into the code

1. Use what the framework has: `i18next`/`react-intl`/`next-intl`, `vue-i18n`, gettext, Fluent, ICU, Android's `strings.xml`, Flutter's `.arb`, Rails I18n.
2. **Find all texts**: buttons, errors, mails, page titles, `alt`, placeholders, validation, dates, PDF, push messages, what the server sends. A pseudo-language (`[!!! Šåvé çhåñgéš !!!]`) shows at a glance what was forgotten and what breaks when it's 40 % longer.
3. **Whole sentences, never glued pieces.** `"Delete " + n + " files"` can't be translated. Placeholders with names: `Delete {count} files from {folder}`.
4. **Plurals** by ICU, not by `if n == 1`: English has 2 forms, Croatian and Russian 3 or 4, Arabic 6, Japanese 1: `{count, plural, one {# file} few {# datoteke} other {# files}}`. Gender likewise (`select`).
5. Keys that say what and where (`cart.empty.title`), with a **note for the translator**: "button, a verb", "Order: the noun", at most 20 characters. "Open" can be a verb or a state.
6. `Intl.DateTimeFormat`, `NumberFormat`, `Collator` for dates, numbers, money, sorting; never by hand. The first day of the week, 24 hours, paper size, order of names and addresses.
7. Language by the user's setting › account › `Accept-Language`, **not by country**; no flags for languages; changeable on every page, each in its own name ("Deutsch"). Websites: own address per language (`/de/`), `<html lang>`, `hreflang`.
8. Missing text: fall back to English, and a check in CI that finds missing and superfluous keys.
9. Room: +35 % for German, no text in pictures, no fixed widths. Right to left (Arabic, Hebrew): `dir="rtl"`, `margin-inline-start` instead of `left`, arrows turned, numbers not. Fonts with the letters it needs.

## Translate

You do it well when you know *where* the text stands. So look at the app first (```browse```), then:

- **A word list first**: the 20 to 50 terms of the app, one translation each, the user agrees. What stays English (names, "Commit")?
- How are people addressed (du or Sie, tu or vous, ti or vi)? One decision for all.
- As a native would write it, not word by word. Buttons as is usual on that system ("Speichern", not "Sichern").
- Placeholders, tags, line breaks, `&` shortcuts stay exactly. Check by code that every translation has the same placeholders.
- Humour, examples, prices, phone numbers, law fit the country.

In portions of a hundred, with the notes along. Then read them **in their place** on screen, each page, in each language: cut off, wrong meaning, mixed languages.

Say honestly how sure you are per language, and mark what someone who grew up with it should look at: slogans, law, medicine, jokes. Machine translation of a few less common languages needs a person.

## Kept up

New texts are found in CI, translations come with the same change or are marked. Weblate or Crowdin when others help. Tests don't look for texts but for roles or ids.
