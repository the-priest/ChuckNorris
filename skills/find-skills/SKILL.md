---
name: find-skills
description: Find skills that others have shared and add them safely. Use when the user asks whether there is a skill for something, or wants skills from GitHub or skills.sh.
license: MIT
metadata:
  title: Find skills
  group: think
  credit: Vercel (find-skills)
  when: find a skill, find skills, is there a skill, add a skill, add skills, install a skill, install skills, more skills, skills.sh, skill/skills + for/find/search/are there/is there/install/more/get/add
---

# Finding and adding skills

1. What is there already? ```skill find <words>``` looks through all that this computer has. Chuck brings many. If one fits, use it.
2. Look outside: ```search``` for "<topic> SKILL.md agent skill github", the lists at `https://skills.sh`, and collections with a good name: `anthropics/skills`, `obra/superpowers`, `mattpocock/skills`, `vercel-labs/agent-skills`, `addyosmani/agent-skills`, `coreyhaines31/marketingskills`, or the maker of the tool it's about.
3. Look before you add: `chuck skills add owner/project --look` lists what is in it, with licence and warnings, and lets nothing in.
4. Judge it as you would a stranger's advice, for that is what it is and it will be followed in later jobs:
   - Who wrote it, how many use it, was it looked after lately?
   - Read the text. Does it do what it says and nothing else? Does it want keys, root, or something kept from the user? Then no.
   - Does it say anything a good worker wouldn't know anyway? Many don't.
5. Tell the user in one or two sentences each what you found: what it does, who it's from, what stood out. Let them choose.
6. `chuck skills add owner/project <name>` lets one in. The user is asked before that; it is theirs to decide.

Afterwards it is there in every new job, and as `/<name>` in the chat. `chuck skills` lists them, `chuck skills remove <name>` takes one away again; Settings › Skills does the same with the mouse.

Nothing good? Then do the job without one, and offer to write one afterwards: ```skill write-a-skill```.
