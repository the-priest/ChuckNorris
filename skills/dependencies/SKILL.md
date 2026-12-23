---
name: dependencies
description: "Check, update and choose packages: what's outdated, what's vulnerable for real, what can go, is it safe to use. Use for npm audit, Dependabot, lock files or picking a library."
license: MIT
metadata:
  title: Dependencies in order
  group: code
  credit: Chuck
  hint: outdated and vulnerable packages
  files: renovate.json, .github/dependabot.yml
  when: npm audit/dependabot/renovate/cargo audit/pip audit, packages/dependencies/package/libraries/library/node modules + outdated/vulnerabilities/vulnerable/update all/up to date/safe to use/safe/trustworthy/maintained/too many/unused/which/clean up/upgrade all
---

# Dependencies

## Where do we stand?

```bash
npm outdated; npm audit --omit=dev; npx knip         # Node
uv tree --outdated; uvx pip-audit; uvx deptry .       # Python
cargo outdated -R; cargo audit; cargo machete        # Rust
go list -u -m all; govulncheck ./...                  # Go
```

`osv-scanner scan -r .` knows them all. (```bash``` in the project; these tools read the project, they change nothing.)

## Vulnerable, but is it *us*?

40 findings are often three. For each: is it in what we ship, or only in the build tool? Do we call the function that's affected (`npm ls X`, `cargo tree -i X`, `govulncheck` says it itself)? Can an outsider get data there? Sort: **now** (reachable, serious), **with the next update**, **not affected, because …** (written down).

Fix: raise the direct dependency that brings it. Not yet possible: `overrides` / `[patch]` for the one below, with a comment and a date to look again. `npm audit fix --force` breaks major versions: not without looking.

## Update

- Small steps, often. Patch and minor together, tests, done. **Major ones one at a time**, with their changelog read (```fetch``` the release notes): ```skill migration```.
- Things that belong together go together (react + react-dom + types).
- A test run, the build, starting it, one look at the main page. Compare the size of the bundle.
- **Not the version from this morning**: hijacked packages are usually found within days. `minimumReleaseAge` in pnpm, Renovate and others: 3 to 7 days, security fixes excepted.
- Let Renovate or Dependabot do the round: grouped, weekly, small ones merged by themselves when the tests are green. That needs tests one can trust.

## A new one: do we need it?

Ten lines of one's own beat a package of ten lines. Otherwise look, really look, don't go by the name:

- **Does it exist, and is it the right one?** Name exactly as in the official docs; look-alikes (`requets`, `crossenv`) are traps, and AI invents names. Link to the repository, does it lead back?
- Alive: last release, answered issues, more than one person. Downloads, who else uses it.
- What does it bring along (`npm ls`, bundlephobia, `cargo tree`)? Does it run a script at install time? `npm view X scripts`; `ignore-scripts=true` as a rule, exceptions by name.
- Licence: MIT, Apache, BSD fine; GPL and AGPL have consequences for what is sold; none at all means: not allowed.
- How hard would it be to get rid of again? Put it behind an own small function if it goes everywhere.

## Keep it safe

Lock file in git; CI with `npm ci`, `--frozen-lockfile`, `--locked`. GitHub Actions pinned to a commit. What isn't used goes out: every package is somebody who may change your program.

At the end a table: package, from, to, why, what was tested; and what you left and why.
