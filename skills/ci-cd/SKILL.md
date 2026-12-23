---
name: ci-cd
description: Set up or fix automatic builds, tests and deployments that are quick and safe. Use when working on GitHub Actions, GitLab CI or another pipeline, or when a pipeline is red.
license: MIT
metadata:
  title: CI and deployment
  group: code
  credit: Addy Osmani (ci-cd-and-automation)
  files: ".github/workflows/*, .gitlab-ci.yml, jenkinsfile, .circleci/config.yml"
  hint: tests and deploys on every push
  when: github actions, gitlab ci, ci pipeline, ci is failing, ci fails, pipeline is red, workflow yml, deploy automatically, automatic deployment, ci cd, pipeline/workflow/github action/ci + red/fails/failing/broken/fix/set up/green/build fails, for every push/on every push/when i push/on each push/whenever i push, deploy + automatically/when i push/on push, run the tests + github/gitlab/on every
---

# CI and deployment

## One that is red

1. Read the log of the first step that failed, from its first error on: `gh run list --branch …`, `gh run view <id> --log-failed`. What comes after is mostly a consequence.
2. Run the same command here, with the same versions. It works here? Then look for the difference: version of the language or a dependency without a lock file, a file that isn't committed, big and small letters in names, time zone, an environment variable, order of tests, little memory, a missing secret (pull requests from forks get none).
3. Fix the cause. Running it again until it is green hides a flaky test: find that one with ```skill debugging```.
4. Never switch off a check to get to green without the user's word.

## A new one

What the project already has decides: the commands in its README, scripts and lock files. The quickest checks first, so that a mistake shows in a minute:

format and lint -> types -> unit tests -> build -> slow tests -> deploy

```yaml
name: ci
on: { push: { branches: [main] }, pull_request: {} }
permissions: { contents: read }
concurrency: { group: "ci-${{ github.ref }}", cancel-in-progress: true }
jobs:
  test:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    steps:
      - uses: actions/checkout@v4   # look up the newest version; others' actions by their commit's full id
      - run: ./the-same-command-as-on-your-computer
```

- **Quick**: cache dependencies by the lock file, run independent jobs side by side, `paths:` for parts of a big project. Over ten minutes nobody waits for it.
- **The same everywhere**: versions fixed, install from the lock file (`npm ci`, `--locked`, `--frozen`).
- **Safe**: `permissions` as small as possible. Secrets only in the store, never printed. Names of branches and titles never straight into `run:` (put them in `env:` first): someone else writes them. No `pull_request_target` with code from a fork. OIDC instead of keys that never end.

## Deployment

- What was tested is what goes out: build once, move that.
- First to a test place, then to a few, then to all. After each a check that it's really alive.
- The way back is one command and has been tried.
- Database changes work with the old and the new version: add, move over, remove later.

Check it before you push: `actionlint`, `yamllint`, or `act`. Then push it only if you were asked to, and watch the first run to the end.
