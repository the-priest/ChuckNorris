---
name: vue-and-svelte
description: "Write and repair Vue 3, Nuxt, Svelte 5 and SvelteKit: reactivity that doesn't react, components, loading data, stores and hydration errors. Use in projects with .vue or .svelte files."
license: MIT
metadata:
  title: Vue, Nuxt, Svelte
  group: code
  credit: Chuck
  files: "*.vue, *.svelte, nuxt.config.*, svelte.config.*"
  errors: "hydration node mismatch, hydration_mismatch"
  when: "vue/vuejs/nuxt/svelte/sveltekit/pinia/vuex/vue router, to svelte/to vue/svelte 5/vue 3"
---

# Vue and Svelte

Versions first (`package.json`): Vue 2 or 3, Svelte 4 or **5** (runes) are written differently. Follow what the project does; don't mix styles in one file.

## Vue 3

- `<script setup lang="ts">`, `defineProps<{…}>()`, `defineEmits`, `defineModel()`.
- `ref()` for everything, `.value` in the script, none in the template. `reactive` loses it when taken apart (`const {a} = state`): `toRefs`.
- What follows from something else is `computed`, not a `watch` that writes. `watch` only for effects outside; clean up in it.
- `v-for` with a **key that belongs to the thing**, not the index. `v-if` and `v-for` not on the same element.
- Shared state: Pinia. Shared logic: a function `useThing()`.
- Doesn't react: `.value` forgotten; an object exchanged that a child holds; a prop taken apart (from 3.5 on it works); a Map in a `shallowRef`.

Nuxt: data with `useFetch`/`useAsyncData` (not bare `$fetch` in setup: loads twice), secrets only in `runtimeConfig` outside `public`, routes under `server/api`.

## Svelte 5

- `let n = $state(0)`, `const d = $derived(n * 2)`, `$effect` only for the world outside, `let { a, b = 1 } = $props()`, `onclick={…}`, `{#snippet}` in place of slots.
- Arrays and objects in `$state` react deep inside; exported from a `.svelte.js` file only as an object or function, not as a bare variable.
- An `$effect` that writes what it reads turns in circles: `$derived`.

SvelteKit: `+page.server.ts` for what is secret and the database, `+page.ts` for what both may see; forms as *actions* with `use:enhance`: work without JavaScript, too. `error()`, `redirect()`. No shared variables on the server: they'd belong to all users.

## Hydration mismatch

Server and browser made something different: date, chance, `window`, language, `localStorage`, wrong nesting (`<div>` in `<p>`). Put it in `onMounted`/`onMount`, `<ClientOnly>`, or a fixed value.

## Check

`npm run check` (`vue-tsc`, `svelte-check`), Vitest with Testing Library, then open it with ```browse```, click, look at the console, narrow and wide. Large lists: virtual scrolling, `v-memo`, `$state.raw`. How it looks: ```skill frontend-design```.
