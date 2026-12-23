---
name: write-spec
description: Write down what should be built and how you'd know it is right, before building it. Use when the user wants a spec, a PRD, requirements or user stories.
license: MIT
metadata:
  title: A spec
  group: think
  credit: Matt Pocock (to-spec) and Addy Osmani (spec-driven-development)
  hint: what exactly a program is to do
  when: write a spec, product requirements, requirements document, user stories, acceptance criteria, specification for, write a prd, a prd for, write down exactly/describe exactly/define exactly + app/should do/program/feature/it, spec/specification/requirements/prd + @make/turn/from/into/for, requirements/user stories + from/notes/turn/into/@make
---

# Writing a spec

A spec says what will be true, not how it is coded. It is there so that a misunderstanding costs a minute and not a week.

1. Gather what is known already: the conversation, files, the project's words for things. Don't start asking from zero.
2. Say your assumptions out loud, in one list, before you write: "I take it that: 1. it's for the web, 2. … Tell me what's wrong." For a big open topic, ```skill grill-me``` first.
3. Write it, short. One page is good, three are a lot.

```
# <Name>

## The problem
Whose, when does it come up, what do they do today?

## The solution
From the user's side. What will be different?

## What it does
1. As a <who>, I can <what>, so that <why>.
   - It's right when: <something that can be checked: input, action, result>
   - … also the odd cases: empty, wrong, no connection, twice, not allowed
2. …

## Decided
What was settled and why: data, interfaces, limits, what is used. No paths or code: they age.

## How it's tested
Where from the outside it can be checked. What similar tests are there?

## Not part of it
What someone could expect, and doesn't get.

## Open
Who has to decide it, and by when?
```

Rules:
- Each "it's right when" can be answered with yes or no. "Fast" becomes "under 200 ms with 10,000 entries".
- Say the same thing with the same word everywhere.
- Must, should, could: say which. If everything is a must, nothing is.
- What you don't know goes under Open. Don't make it up.

Save it where the project keeps such things (`docs/`, `specs/`). Let the user read it, and change it when they decide otherwise: a spec that is no longer true does harm. For building it, go on with ```skill write-plan```.
