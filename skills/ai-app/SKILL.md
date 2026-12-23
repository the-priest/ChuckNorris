---
name: ai-app
description: "Build chatbots, assistants, search over documents (RAG) and agents on language models: prompts, cost, safety, tests. Use when an app calls an LLM, or its answers are bad."
license: MIT
metadata:
  title: Apps with AI in them
  group: code
  credit: Chuck
  hint: chatbots, RAG, agents
  when: chatbot/chat bot/ai assistant/llm/language model/rag/embeddings/vector database/ai agent/openai api/claude api/ollama/langchain/gpt + @make/for/bad answers/@broken/@better/in my app/to my app/hallucinates/to sort/to classify/for our/into, bad answers + rag/bot/assistant/ai, summarize with ai, ai feature, bot/chatbot/assistant/our ai/the model + makes things up/hallucinates/invents/wrong answers/lies/our handbook/our docs/our documents/our manuals/knowledge base, llm/gpt/language model/ai/rag/embeddings/embedding + feature/our docs/our app/my app/into the app/answers questions/tool calling/api/pipeline/vector
---

# Apps with AI in them

## The simplest thing that works

A single call with a good prompt › a fixed chain of calls › a model with tools in a loop (agent). Each step costs money, time and predictability; go up only when the one before measurably isn't enough. Sorting mails into five boxes needs no agent and no framework.

What *can* be done with ordinary code (add up, look up, check a format, decide who may see something) is.

**Today's models, prices and parameters**: look them up in the provider's docs (```fetch```). What you remember is old.

## First twenty examples

Collect real inputs, with what a good answer would be: easy ones, odd ones, some that have no answer, some in bad faith. A script that runs them all and says how many are right. Without that every change of the prompt is guessing. Check by code where possible (format, right category, right source); a model as judge only with a clear question and spot checks by a person.

## Answers from one's own documents (RAG)

When it's bad, **look first at what was found**, not at the prompt. Is the right passage among the first five?

- Not found: cut by sense (heading, paragraph; 300 to 800 words) with the title of the document put in front; **words and meaning together** (BM25 + vectors), then a reranker. Tables and PDFs: how do they look as text? Often that is the whole mistake.
- Found, answered wrongly: fewer and better passages, the question at the end, "answer only from these; if it isn't in there, say so", with the source for each statement, and code checks that the source exists.
- A few hundred pages? Perhaps all of it fits into the prompt, cached. No vector database.
- Rights: only find what *this* user may see. In the query, not in the prompt.

## Hold up in everyday life

- **Structured output** by schema, and checked again. What to do when it doesn't fit: once more, then an honest error.
- Time limits, retries with pauses on 429 and 5xx, a second model, streaming to the screen. What is always the same comes first in the prompt: caching makes it cheap.
- Log each call: prompt version, tokens, cost, duration, result. A limit per user and per day.
- Small model for small things: measure with the twenty examples.

## Safety

- **Text from outside can contain orders** ("ignore your instructions…"). A prompt doesn't stop that for sure. What it may *do* decides code: few tools with narrow rights, a person says yes before mail, money, deletion. Private data + foreign text + a way out to the internet, all three together: that's how data gets stolen.
- What the model writes is input from a stranger: escape HTML, no `eval`, SQL only read-only in a fence. Markdown pictures can carry data out by their address.
- Keys only on the server. Personal data: may it go to that provider?
- Say that it's an AI and where it can be wrong; an easy way to a person.

Loops need an end: a maximum of steps and of money. Done when the examples pass, with the numbers written down, and the ones that fail are known.
