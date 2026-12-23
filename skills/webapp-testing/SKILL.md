---
name: webapp-testing
description: Try a web app in a real browser and write end-to-end tests that don't flake. Use when a web feature should be tested by clicking through it, or for Playwright tests.
license: Apache-2.0
metadata:
  title: Testing web apps
  group: code
  credit: Anthropic (webapp-testing) and Addy Osmani (browser-testing-with-devtools)
  files: playwright.config.ts, playwright.config.js
  hint: tries a web app in a real browser
  when: end to end test, e2e test, e2e tests, test the web app, test my web app, test the website, playwright test, playwright tests, with playwright, click through + site/app/website/page/shop, see if everything works + site/app/page/website/click, playwright/cypress/selenium + test/tests/write/fix, test + website/webapp/web app/checkout in the browser/in the browser/whole site, end to end + test/tests
---

# Testing a web app

## Get it running

A static page: open the file. Otherwise start its server with ```bg start```, wait until it answers (`curl -s -o /dev/null -w '%{http_code}' …`), read its log if it doesn't. Stop it when you're done.

## Look, then act

With ```browse```: open, wait until it has settled, read what is on the page, take a picture. Only then decide what to click. Names and roles as they are on the page, not as you guess them from the code.

After each action look at three things: the page, the console (errors, warnings), the network (4xx, 5xx, calls that never end). A page that looks right with a red console isn't right.

## What to try

1. The main way through, as a new user does it.
2. The same with an error in it: empty, wrong, far too long, `<script>`, emoji, a double click on "Send", back and forward, reload in the middle, two tabs.
3. The server answers slowly, with an error, or not at all.
4. A narrow phone, a wide screen, dark mode, only the keyboard.

## Write it down as a test

Use the runner the project has; for a new one, Playwright.

```ts
test('an expired coupon is refused', async ({ page }) => {
  await page.goto('/cart');
  await page.getByLabel('Coupon').fill('OLD10');
  await page.getByRole('button', { name: 'Apply' }).click();
  await expect(page.getByRole('alert')).toHaveText('This coupon has expired');
});
```

So that it doesn't fail by chance:
- Find things as people do: role, label, text; `data-testid` if there is no other way. Never long CSS paths.
- Never wait a fixed time. `expect(…)` waits by itself; or wait for the answer that matters.
- Each test makes its own data and could run alone, in any order, at the same time as the others.
- Other people's services are faked at the network (`page.route`), your own app runs for real.
- Few of them: the ways that cost money or trust when they break. Details belong in faster tests below.

Break the code on purpose for a moment: does the test notice? Then run it ten times in a row (`--repeat-each=10`). Report what you tried, what broke, with a picture, and the last lines of the run.
