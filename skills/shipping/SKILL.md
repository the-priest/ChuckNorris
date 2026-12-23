---
name: shipping
description: "Get software ready to go live: checks, rollout, watching it, the way back. Use when the user is about to launch, deploy to production, publish a package or cut a release."
license: MIT
metadata:
  title: Going live
  group: code
  credit: Addy Osmani (shipping-and-launch)
  hint: checks before going live
  when: production ready, ready for production, deploy to production, cut a release, publish the package, release checklist, launch checklist, ready to go live, before we go live, before i go live, take it live, ready to go live/ready for release/ready to ship/ready to launch, before release/before the release/before we release/before launch, go live/going live + what/checklist/missing/ready/we/monday/tomorrow, release + missing/checklist/prepare/ready
---

# Ready to go out

Go through this and **check** each point; a point you only believe is open. Leave out what doesn't apply.

**It works**
- Tests, types, linter and a build from a clean checkout are green. Nothing skipped, no debug output, no `TODO` that matters.
- The main ways through it were really used, as a new user, on a phone too. Wrong input and a lost connection were tried.

**It is safe**
- No secrets in code, history, bundle or logs. Dependencies checked (`npm audit`, `cargo audit`, `pip-audit`).
- Who may do what is checked on the server. Limits on tries and sizes. HTTPS, security headers.
- Personal data: only what is needed, with a privacy page where the law wants one.

**It holds**
- Tried with real amounts of data. Timeouts on everything that goes over the network.
- Backups exist **and one was restored** to see that it works.
- Database changes run on a copy of the real data, and go together with the old version of the program.

**You'll notice when it breaks**
- Errors are collected somewhere, with the version. A check from outside that it is alive. Someone gets the message.

**People can find it**
- Title, description, favicon, picture for sharing, 404 page, `robots.txt`; docs and changelog are up to date.

**For a package**: the version follows semver; look at what goes in (`npm pack --dry-run`, `cargo package --list`, `python -m build` and `twine check`); licence and README are inside; install it in an empty folder and use it.

## Going out

1. Write down the way back before you begin: which command, how long, what about the data? Try it.
2. At a time when someone is there afterwards.
3. In steps if there is a way: test system, a few users, all.
4. Watch errors, speed and the main numbers for the first hour. Decide beforehand what makes you go back.
5. Tell the user: what is out, where, what you saw, what is still open.

Deploying, publishing and tagging can be seen by others and are hard to take back: do them only when the user said so, and name exactly what goes where.
