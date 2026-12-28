---
name: local-ai
description: "Run language models on this computer: which model fits its memory and graphics card, Ollama and llama.cpp, speed, and connecting programs to it. Use for local, private or offline AI."
license: MIT
metadata:
  title: AI on this computer
  group: computer
  credit: Chuck
  hint: "Ollama, llama.cpp, which model fits"
  when: "ollama/llama cpp/llamacpp/lm studio/lmstudio/gguf/koboldcpp/open webui/vllm/localai, run/use/install/set up/want + local model/local llm/local ai/llm locally/ai locally/model locally/ai offline/offline ai/private ai, which/best/what + local model/local llm/model fits/model can i run, llm/llms + run/locally/own/this pc/computer, run + an llm/a local model/a model locally"
---

# AI on one's own machine

Free, private, works without a network. Honest at once: what fits into a laptop is weaker than the big services. Good for summaries, rewriting, simple code, sorting, questions about own texts.

## What fits?

Look: `free -g`, graphics memory (`nvidia-smi`; AMD: `cat /sys/class/drm/card*/device/mem_info_vram_total`), processor (`lscpu`, AVX2).

Rule of thumb: a model of N billion parameters at 4 bits (`Q4_K_M`) takes about **0.6 × N gigabytes**, plus 1 to 3 for the conversation. It has to fit *whole* into the graphics memory to be quick; the rest in ordinary memory works, slowly.

| Memory for it | Size |
|---|---|
| 4 GB | 3 to 4 billion |
| 8 GB | 7 to 9 |
| 12 to 16 GB | 12 to 14, or up to 24 tight |
| 24 GB | 27 to 32 |
| 32 GB ordinary memory, no card | *mixture* models (30B-A3B): only a part of them works at a time, so they are quick even there |

**Models change every month**: ```search``` for what is good now in this size, don't name one from memory. For its job: general, code, seeing pictures, embeddings.

## Set it up

- **Ollama**: easiest. From the distribution (Arch and CachyOS: `ollama-cuda`, `ollama-rocm`, `ollama-vulkan`), service on, `ollama run <model>`. `ollama ps` says how much of it is on the card.
- **llama.cpp**: quicker to have new things, more to set. `llama-server -m model.gguf -ngl 99 -c 8192`; Vulkan build for AMD and Intel graphics.
- **LM Studio**, **Open WebUI**: with a window.

AMD built into the processor: Vulkan mostly works better than ROCm. Memory it may take is set in the BIOS or grows by itself.

## Quicker

1. Whole on the card? If not: smaller model or fewer bits (not below Q4, better a smaller model).
2. Context as long as needed, not longer: it costs memory (`num_ctx`). Too short and it forgets the beginning, silently.
3. Without a card: as many threads as real cores, memory in two channels.

Measure: `ollama run --verbose`. Reading aloud speed is about 5 tokens a second; below that nobody likes it.

## Use it

It speaks like OpenAI's: `http://localhost:11434/v1`, any key. Chuck can work with it, too: Settings › AI. For real jobs with tools take one that can call tools, at least 14 billion, context 16,000 and more.

Leave it on `localhost`. Open to the network (`OLLAMA_HOST=0.0.0.0`) means: anybody there may use it, there is no password.

Trouble: *out of memory* → smaller; nonsense → wrong template or broken file; only the processor works → driver, group `render`, log (`journalctl -u ollama`).
