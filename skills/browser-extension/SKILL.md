---
name: browser-extension
description: Build an extension for Chrome, Firefox, Edge or Brave with few permissions, test it and publish it. Use for add-ons that change pages, block things or add buttons to the browser.
license: MIT
metadata:
  title: Browser extensions
  group: code
  credit: Chuck
  when: chrome extension/browser extension/firefox addon/firefox add on/firefox extension/browser addon/browser plugin/userscript/tampermonkey/chrome plugin/edge extension, extension/addon + browser/chrome/firefox + @make/that
---

# Browser extensions

**One small change to one site?** A userscript (Violentmonkey) or a few lines of CSS (Stylus) is enough, and done in ten minutes. Say so. A bookmarklet for a single action.

## Parts

Manifest V3, the same code for Chrome, Edge, Brave and Firefox:

```json
{ "manifest_version": 3, "name": "Quiet comments", "version": "1.0.0", "description": "Hides comments on …",
  "permissions": ["storage"], "host_permissions": ["https://www.example.com/*"],
  "content_scripts": [{ "matches": ["https://www.example.com/*"], "js": ["content.js"], "css": ["content.css"], "run_at": "document_start" }],
  "action": { "default_popup": "popup.html" }, "icons": { "48": "48.png", "128": "128.png" },
  "browser_specific_settings": { "gecko": { "id": "quiet-comments@example.com" } } }
```

- **Content script**: in the page, sees its DOM, not its JavaScript variables (`"world": "MAIN"` for that).
- **Service worker** (`background`): for events. It sleeps after 30 seconds, so nothing is kept in variables: `chrome.storage`. Listeners at the top level, timers with `chrome.alarms`. Firefox uses `"scripts"` instead of `"service_worker"`: give both.
- **Popup, options**: small pages, no inline scripts.
- Between them: `chrome.runtime.sendMessage`; return `true` from the listener when the answer comes later.

## Few rights

Each permission is a warning at installing and a question at review. `activeTab` + `scripting` (only after a click) instead of `<all_urls>`. No `tabs` just to open one. Optional ones asked for when needed. **No code from the net**: everything is in the package.

## Pages that live

Single-page sites change without loading: a `MutationObserver` on the smallest part that matters, with a pause, and marked what was handled. Hiding with CSS at `document_start` doesn't flicker; removing with JavaScript does. Choose by `aria-*`, `data-*`, structure; class names like `x1y2z3` are gone next week. Text from the page never by `innerHTML`. Own elements in a shadow root, so that neither spoils the other's looks.

## Test

Chrome: `chrome://extensions`, developer mode, "Load unpacked"; errors stand there, the service worker has its own console. Firefox: `npx web-ext run`, `web-ext lint`. For yourself automatically: Playwright with `launchPersistentContext` and `--load-extension=…` in Chromium, then real pages and pictures. Try: page reloaded, site navigated inside, two tabs, private window, extension updated while a page is open ("Extension context invalidated"), browser restarted.

## Publish

Chrome Web Store: 5 dollars once, a ZIP, pictures (1280 × 800), a reason for each permission, what happens to data; review takes days. Firefox: addons.mozilla.org, free; built code needs its source with it. Only for oneself in Firefox: `web-ext sign --channel unlisted`. Edge has its own store, Brave uses Chrome's.

If it collects anything, say what and why, or better: collect nothing. Raise the version with every upload.
