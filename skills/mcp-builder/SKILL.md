---
name: mcp-builder
description: Build an MCP server whose tools an AI really gets along with. Use when the user wants to connect a service, API or program to AI assistants through the Model Context Protocol.
license: Apache-2.0
metadata:
  title: MCP servers
  group: code
  credit: Anthropic (mcp-builder)
  hint: tools for AI assistants
  when: mcp server, build an mcp, model context protocol, mcp tools, connect to ai assistants, mcp + server/tool/tools/build/write/make/for our
---

# Building an MCP server

It is good when an AI that has only the tools' names and descriptions can do real work with it.

## 1. Find out

- The protocol and SDK change: read today's docs (`modelcontextprotocol.io`, the README of the TypeScript or Python SDK) with ```fetch```. Don't write it from memory.
- The service's API: how to log in, limits, paging, what its errors look like.
- What do people want done with it? Write down five real tasks. They decide which tools there are.

## 2. The tools

- **Tasks, not endpoints.** One `create_event` that also finds free time beats three calls the AI has to put together. But keep plain reading and searching, so it can do what you didn't think of.
- Names with the service in front, a verb, clear: `tracker_search_issues`.
- The description says what it does, when to use it and when not, what comes back. Written for someone who can't ask.
- Every argument has a type, a description, an example, limits and a default. A choice is an enum.
- **Short answers**: names instead of internal ids where both work, only fields that matter, paged with a sensible size, `format: concise | detailed`. Cut long ones and say how to get the rest.
- **Errors that help**: "No project `foo`. There are: bar, baz", not "404".
- Mark them: `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`.

## 3. Build

- TypeScript with zod or Python with pydantic. `stdio` for something on the user's computer, streamable HTTP for a server.
- One shared client: login, timeouts, trying again on 429, paging, turning errors into words.
- With `stdio`, logs go to stderr. Anything else on stdout breaks the protocol.
- Keys from the environment, never as an argument, never in an answer. Check every input: an AI passes on what a stranger wrote in a page. No shell put together from text. Changes that can't be undone need an argument that says so.
- An HTTP server on this computer listens on 127.0.0.1 and checks `Origin`.

## 4. Try it

1. It builds; `npx @modelcontextprotocol/inspector` lists and calls each tool, with bad input as well.
2. Connect it to Chuck (Settings › Tools, or `mcp.json`), and do the five tasks with it as a user would say them. Where the AI picks the wrong tool, asks twice or drowns in text, change names, descriptions and answers, then try again.
3. Write ten questions with one sure answer each that need several calls, to see later whether a change made it better or worse.

Give the user: how to start it, how to connect it, which keys it needs and where to get them, what it can't do.
