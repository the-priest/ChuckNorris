---
name: status-update
description: Write the update, report or announcement that a team, boss or client reads in one minute. Use for weekly updates, project status, incident reports, meeting notes and internal news.
license: Apache-2.0
metadata:
  title: Updates and reports
  group: work
  credit: Anthropic (internal-comms)
  hint: reports and news for a team
  when: status update, status report, weekly update, weekly report, progress report, announce to the team, write a post-mortem, write up the meeting, write the meeting minutes, write an incident report, write the standup, what i did/what we did/what ive done + this week/today/last week/this month/boss/team, weekly report/weekly update/monthly report/status report/project report/progress report + @make/for/boss, tell my boss/tell the team/update the team/update my boss, post mortem/incident report + @make/for/outage
---

# Updates people read

Who reads it, what do they have to know or decide, how did the last ones look? Keep that form. Get the facts yourself: commits, tickets, calendar, mails, files. Then ask only for what is missing.

**The most important thing is in the first sentence.** Then numbers instead of adjectives, names instead of "we should", dates instead of "soon". Bad news early and plainly, with what is being done.

**Weekly** (30 to 60 seconds to read)
```
<Project>, week of <date>. <On track | at risk | late>, <why in one sentence>
Done: 1 to 3 things, each with its result ("Checkout live: 12 % fewer drop out")
Next: 1 to 3 things, who, by when
In the way: what I need, from whom, by when
```

**News for all**: what changes, for whom, from when, what do I have to do? Why comes after that. Where to ask.

**Meeting**: date, who was there. **Decided** first. Then **to do**: who, what, by when. Then open points. What was said only if it matters. From a recording: ```hear```.

**Something went wrong**
```
What happened, from when to when, who was hit, how badly
Course of events, with times
Cause: why, and why again, down to something that can be changed
What helped, what cost time
What we change: action, who, by when
```
Without blame: "the script had no check", not "Tom didn't check". Say what isn't known yet.

**To a client**: what they got, what comes next, what you need from them. No inside talk. No surprises in the bill: say it before.

Shorten it by a third at the end. No "as you all know", no thanks to everybody, no jargon that a new colleague wouldn't understand. Invented progress is worse than none: if a number isn't there, say so. For a report as a file, ```write``` a .docx or .pdf.
