---
name: write-a-skill
description: "Make a skill: a how-to that Chuck and other AI agents read when a job needs it. Use when the user wants Chuck to do something their way every time, or wants to share a skill."
license: Apache-2.0
metadata:
  title: Write a skill
  group: think
  credit: Anthropic (skill-creator) and Matt Pocock (writing-for-agents)
  when: write a skill, make a skill, create a skill, skill for chuck, remember how to do this, always do it this way
---

# Writing a skill

A skill is a folder with a `SKILL.md`. Its description is seen in every job, its text only when it's needed.

```
---
name: monthly-report
description: Makes our monthly sales report from the CSV exports. Use when the user asks for the monthly report or the sales numbers.
---

# Monthly report
1. …
```

## Get the matter first

Best from a job that just went well: what was done, in which order, what did the user correct, what was surprising? Otherwise let them tell you, or do it together once. Ask for one real example of the result.

Is it worth a skill? A wish that always holds ("answer in German") belongs in `~/.config/chucknorris/CHUCK.md`; a fact in ```remember```; a job at fixed times is a ```routine```. A skill is for *how to do* a certain thing.

## Write

- **Description**: what it does and when to use it, with the words people really say. It alone decides whether the skill is found. Under ~200 characters.
- **Name**: lower-case letters, digits, dashes.
- Only what a clever newcomer wouldn't know: your order, names, places, tastes, traps. Leave out what everybody knows.
- Say why, then it also fits the case you didn't think of. "Never" and "always" only where it really hurts.
- Steps with a clear end: "done when the sum matches the export".
- One good example instead of five rules.
- Short: one page. More goes into files beside it (`reference/…`, `template.docx`), named in the text with when to read them. What is the same each time as a script in `scripts/`.
- No passwords or keys.

## Keep it

```skill save <name>``` with the whole text in the block puts it into `~/.config/chucknorris/skills/<name>/SKILL.md`. Files beside it with ```write``` in the same folder. For one project only: `.agents/skills/<name>/` in the project, where other agents find it, too.

## Try it

Do a real job with it, as if you had never seen the matter: is it found by its description, is it understood, does the right thing come out? Change what tripped you and try again with a second, different case. In a chat the user starts it with `/<name>`.

To share it: put the folder into a public GitHub project; others get it with `chuck skills add owner/project`.
