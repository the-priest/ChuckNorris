---
name: write-plan
description: Turn a spec or a big wish into a plan of small steps that can each be checked. Use before work that takes many steps, or when the user wants a plan or a task breakdown.
license: MIT
metadata:
  title: A plan
  group: think
  credit: Jesse Vincent (writing-plans) and Addy Osmani (planning-and-task-breakdown)
  hint: steps for a bigger job
  when: implementation plan, make a plan, write a plan, plan this out, break it down, break this down, task breakdown, a roadmap for, make a roadmap, step by step + before we start/plan/how would you/build this, how would you + build/approach/tackle/do this, roadmap/action plan/project plan/work plan + @make/for/months/next, before we start + plan/how, plan + for the project/this project/the work/how to build, small steps/steps/into tasks/roadmap + before you start/before we start/before coding/feature/break this/break down/plan
---

# Writing a plan

Someone who is good at their work but knows nothing of this project should be able to follow it without asking.

## First understand

Read what is there: the code it touches, how similar things were done, the docs. Clear up what would change the plan (```skill grill-me``` if a lot is open). Put into the plan what you found, not what you suppose.

If the wish holds several independent things, make a plan for each: each leaves something that works.

## Cut it

- **Thin and all the way through**: "a user can save one note" through page, server and database, rather than "all tables", "all pages". The first step already works from end to end.
- The riskiest first: what might show that the whole way is wrong. If nobody knows whether it works, step one is a quick try (```skill prototype```).
- One step is one thought: it can be done, checked and committed alone. More than ~5 files or an "and" in its name: cut it again.
- Say what depends on what, and what could be done at the same time.

## Write it

```
# <What will be there afterwards>
Goal: one sentence. How: two or three sentences. Fixed: versions, rules, what must not change.

## 1. <What works after it>
Files: new src/notes/store.ts, changed src/app.ts:40-60, test tests/notes.test.ts
Gives: saveNote(text: string): Promise<NoteId>   (the names later steps rely on)
- [ ] Test: an empty note is refused with "Write something first"
- [ ] …
Check: `npm test -- notes` is green; a saved note is there after a reload

## 2. …
```

- Real names, paths, values, messages, commands. Not "handle errors properly", "add tests", "like step 2": write what is meant.
- Every step ends with a check that can fail.
- After every few steps a point to stop and look at the whole.
- At the end: open questions, risks, and what is not part of it.

## Read it again

Is every wish from the spec in a step? Do names and types agree in all steps? Is anything there that nobody asked for? Put it right, then show it.

A plan is for work, not for its own sake: a change that takes ten minutes needs none. Save it as a file if it's long; keep the steps in ```plan``` while you work, and change the plan when you learn better.
