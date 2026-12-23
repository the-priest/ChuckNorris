---
name: open-source
description: Get a project ready to be public, choose a licence, and take part in others' projects without friction. Use for first contributions, maintainers' work, releases and licences.
license: MIT
metadata:
  title: Open source projects
  group: code
  credit: Chuck
  hint: licences, going public, contributing
  files: contributing.md, code_of_conduct.md
  when: open source/opensource + contribute/project/license/licence/make/ready/publish/release/first/maintain/find, license/licence + which/choose/mit/gpl/apache/for my code/for my project/should i use, repo/repository/project + ready to be public/make it public/go public/be public/before i publish/good first issue, publish/release/open source + my library/my project/my code/my tool/package + others/public/npm/pypi/crates/github/community
---

# Open source

## Making one's own public

1. **Look for what mustn't be out there, in the whole history**: `gitleaks git .` or `trufflehog git file://.`; `git log --all --format='%an %ae' | sort -u` (private addresses), names of customers, internal hosts, data in tests. Something in old commits: change the key, and start with a fresh history if need be. Public once means public for ever.
2. **Is it theirs?** Written at work or for a customer: the employer may own it. Code copied from elsewhere, fonts, pictures, data: may they be passed on?
3. **Licence**, or legally nobody may use it:
   - MIT or BSD: do what you like, name me. The usual one.
   - Apache-2.0: the same, with a patent clause.
   - GPL-3.0: whoever passes it on changed has to open it too. AGPL-3.0: also when it only runs as a service.
   - MPL-2.0: only changed files stay open. Texts and pictures: CC BY 4.0.
   - What do the dependencies allow? GPL inside means GPL outside. This isn't legal advice; for a firm somebody has to look.
   `LICENSE` file with year and name, and the SPDX name in the package.
4. **README**: what, for whom, a picture, install in one line, the first use in five, what it can't do. ```skill documentation```.
5. From a fresh clone on a clean machine (container): does it build with what's written there?
6. CONTRIBUTING (how to build, test, what is welcome), SECURITY (where to report privately), issue forms, CI for pull requests **without secrets for strangers** (`pull_request`, not `pull_request_target` with their code).
7. Tag, release with notes, topics on GitHub. Then tell people: ```skill launch```.

## Taking part elsewhere

- Pick what you use yourself. Is it alive: answered issues, merged pull requests in the last weeks? `good first issue`, but documentation, a failing test, or a confirmed bug are just as good.
- **Read CONTRIBUTING, and what it says about AI help.** Some want it named, some don't want it at all. Keep to it.
- Say something in the issue before you spend a week. One matter per pull request, small. Their style, not yours. Test with it. Explain *why*, how you checked it.
- They read it in their free time: polite, patient; a friendly question after two weeks. A "no" is theirs to say.
- The user must understand and stand behind every line that goes out under their name. You prepare it, **they send it**.
- A security hole never as a public issue: SECURITY.md or GitHub's private report.

Bug report: what you did, expected, got; version, system; the smallest example. Search first whether it's known.

## Looking after one

- Promise little, keep it. "I look at it once a week" in the README is honest.
- Sort issues: bug with proof, wish, question. No is a full answer; with a reason, and thanks.
- Versions by SemVer, changelog for people, breaking changes with a way across. Releases by CI, not from the laptop; trusted publishing instead of tokens; two-factor.
- Two people with keys. Say openly when you can't go on.
