---
name: security-review
description: Look for security holes in code and its dependencies, and prove them. Use when the user asks if an app is safe, wants an audit, or touches logins, uploads, payments or secrets.
license: MIT
metadata:
  title: Security review
  group: code
  credit: Addy Osmani (security-and-hardening)
  when: security review, security audit, security holes, is my code safe, is my app secure, owasp, harden my app, look for vulnerabilities, find vulnerabilities, check for vulnerabilities, for sql injection, for xss, hack/hacked + this app/our app/my app/the app/into my site/api, vulnerabilities/vulnerability/security problems/security issues/security holes/exploit/exploits + code/repo/app/@check/login/api/project/look for/find, audit + repo/code/security/app, code/app/api/login + secure/insecure, break into/hack into/get into/attack/break in/steal data from + api/app/site/server/shop/endpoint/system/service/website, sql injection/sql injections/xss/csrf/vulnerabilities/vulnerability/security holes/security hole/insecure/exploitable + app/code/site/repo/project/this/any/find/fix/are there
---

# Security review of code

Think like the one who wants in. Every place where something from outside reaches something that matters is worth a look; the rest isn't.

## 1. Draw the borders

List what comes in (requests, uploads, webhooks, files, environment, messages from other services, text that an AI reads) and what matters (accounts, money, personal data, the server itself). Your review follows each way from the first to the second.

## 2. Go through it

- **Who may do this?** For every route or action: is it checked that someone is logged in, *and* that this thing is theirs? Change an id in the request to someone else's: that is the most common hole there is.
- **Injection**: text put together into SQL, shell commands, paths, HTML, templates, regular expressions, headers. Fix with parameters and encoders, not by filtering characters.
- **Files**: `..` in names, type trusted by its ending, size without limit, stored where it is served or run, archives unpacked without a check.
- **Requests the server makes** to an address a user gave (reaching internal machines, `169.254.169.254`).
- **Logins**: passwords hashed with argon2id, scrypt or bcrypt; a new session after login; cookies `HttpOnly; Secure; SameSite`; limits on tries; reset links that expire and work once; the same answer whether an account exists or not.
- **Tokens**: signature *and* expiry checked, algorithm fixed, not in addresses or logs.
- **Browser**: output encoded, `dangerouslySetInnerHTML`/`v-html`/`innerHTML`, CSP, CORS that isn't `*` with cookies, CSRF.
- **Secrets**: `git log -p -S` and a search for `key`, `secret`, `token`, `BEGIN .* PRIVATE KEY`. One that was ever committed is known: it has to be replaced, deleting it isn't enough.
- **Doing it twice or at once**: coupons, balances, limits checked before and changed after.
- **Errors and logs** that tell a stranger too much, or hold passwords.
- **AI features**: text from a user, page or file reaches a model that has tools; what the model says goes into SQL, HTML or a shell.
- **Dependencies**: `npm audit`, `pip-audit`, `cargo audit`, `govulncheck`. Does the project use the part that is affected? A finding that can't be reached is a note.

## 3. Prove each one

On the user's own copy only: the exact request or input, and what it gives. Harmless proof (`id`, a row that isn't yours in a test database), never damage, never against a system that isn't theirs. What you couldn't try, mark "not proven" and say what would settle it.

## 4. Report

Worst first, each with: what someone can do with it, how (the steps), where (`file:line`), the smallest fix. Critical: anyone can do it and it costs data, money or the machine. High: needs an account or some luck. Medium, low: the rest. Say too what you looked at and found in order, and what you did not look at.

Fix only what you were asked to fix, one hole per commit, each with a test that tries the attack.
