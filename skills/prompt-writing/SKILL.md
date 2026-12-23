---
name: prompt-writing
description: Write or repair prompts and system prompts so that an AI does what is meant, every time. Use when a prompt gives poor, unsteady or too long answers, or a bot needs instructions.
license: MIT
metadata:
  title: Writing prompts
  group: code
  credit: Chuck
  hint: prompts that work every time
  when: prompt/system prompt/prompts/custom instructions/instructions for + @better/@make/for a bot/for chatgpt/for claude/for a support bot/for an ai/rewrite/for midjourney/bad results, prompt + good/write/for/better/improve/chatgpt/midjourney/claude/gemini/results
---

# Writing prompts

## What is it to do?

Before you write: three real inputs and, for each, the answer they'd be happy with. Most bad prompts are unclear wishes. If they have a prompt that disappoints: what came out, and what was wrong with it? Try it yourself before you change it.

## What belongs in

1. **The situation, as to a new colleague**: who is it for, what is it used for, what do they know already? "Reads it on the phone between two patients" does more than "be concise".
2. **The task**, said positively. "Answer in two sentences" works better than "don't be verbose".
3. **The material**, clearly fenced off (`<contract>…</contract>`) and marked as material, not as orders.
4. **What it should look like**: length, form, language. For a program: a schema.
5. **An example or three**, when form or tone matters. They weigh more than any rule: they must be as you want it, and differ from each other, or their accidents get copied.
6. **The hard cases**: what if something is missing, unclear, contradictory, out of its field? "Say so and ask" has to be allowed, or it invents.
7. Why: a rule with a reason also gets applied where you didn't foresee it.

What stays the same comes first, what changes last; with long material the question at the end.

## What can go

- SHOUTING, "very important", "take a deep breath", tips and threats, "you are a world-class expert": today's models don't need it, and too much emphasis makes them overdo that one rule.
- What it would do anyway. Try leaving a sentence out: does anything get worse? No? Out.
- Rules against single accidents that have piled up and contradict each other. Say the principle behind them once.
- Orders for *how* to think step by step, with models that think by themselves. Say what counts and how to check it.

## System prompt for a bot

Who it is and for whom › what it helps with and what it doesn't (with what it says then) › what it knows (facts, prices, hours, with date) › tone, with two example answers › when it hands over to a person › what it never does (promise refunds, give legal advice, speak about other customers). **Secrets don't belong in it**: people get it out. What must hold for sure is enforced by code.

## Pictures

Subject, action, place, light, distance and angle, style or technique, format. Concrete nouns instead of "beautiful, epic, 8k". Few things. What must *not* be there: say what is there instead.

## Test

Run the old and the new prompt on the same inputs, several times each, among them an odd one, an empty one and one that tries to break it. Put the results side by side and let them choose. Change one thing at a time. Keep versions with date and reason; a new model means testing again.

Give them the finished prompt in one block to copy, and in two lines what you changed and why.
