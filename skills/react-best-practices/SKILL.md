---
name: react-best-practices
description: "Make React and Next.js code fast: no waterfalls, small bundles, few re-renders. Use when writing, reviewing or speeding up React components, pages or data loading."
license: MIT
metadata:
  title: React, fast
  group: code
  credit: Vercel (react-best-practices)
  files: next.config.js, next.config.ts, next.config.mjs
  when: re-render, rerenders, react component, react app, server components, my react, react project, react hook, react hooks, next.js app, nextjs app, my next.js, react/next js/nextjs + renders/slow/best practice/built right/hooks/component/state/performance/refactor/review/rerender/too often/app/page/fix, usestate, useeffect
---

# React and Next.js, fast

In the order of what it brings. Measure first (React Profiler, `next build` output, Lighthouse), fix the biggest, measure again.

## 1. Waterfalls: waiting one after the other

- Requests that don't need each other start together: `Promise.all([a(), b()])`. One that needs another's answer starts as soon as that is there, not after all.
- `await` only in the branch that uses the result; cheap checks before slow ones.
- Start fetching where the page starts, not in a child after it has rendered. Split server components so that siblings load at the same time.
- `<Suspense>` around the slow part, so the rest shows at once.

## 2. What the browser has to download

- Import from the file, not from a barrel (`lucide-react/dist/esm/icons/check`), or switch on `optimizePackageImports`.
- Heavy parts (editors, charts, maps) with `next/dynamic` or `React.lazy`, loaded when they're needed, preloaded on hover.
- Analytics and chat widgets after hydration.

## 3. On the server

- Check who may do it inside every server action, as in an API route: anyone can call it.
- No request's data in module-level variables: they are shared between users.
- `React.cache()` for one request, an LRU or the data cache between requests. Reading a file or font once, outside the handler.
- Send client components only the fields they use. Don't send the same data twice.
- Logging and mail with `after()`, so the answer doesn't wait.

## 4. Data in the browser

- SWR or TanStack Query rather than `fetch` in `useEffect`: no doubled requests, a cache, retries.
- One global listener shared by all, `{ passive: true }` for scroll and touch.
- What is in `localStorage` has a version, and reading it is in `try`.

## 5. Re-renders

- Don't keep in state what can be worked out while rendering; no effect to set it.
- What an action causes belongs in its handler, not in an effect that watches for it.
- Subscribe to what you show: `isMobile`, not the width in pixels. Read state only used in a handler inside the handler.
- `setItems(prev => …)`; `useState(() => slow())`; effects depend on simple values, not objects.
- Never define a component inside another: it is a new one each time and loses its state.
- `memo` for parts that are slow to draw, with defaults for objects outside the component. With the React Compiler on, leave this to it.
- `useTransition` for updates that may lag, `useDeferredValue` for slow lists while typing, `useRef` for what changes often and isn't shown.

## 6. Drawing

- `content-visibility: auto` for long lists. Static JSX outside the component.
- `count > 0 ? <X/> : null`, not `count && <X/>`: 0 is shown.
- What is only known in the browser (theme, stored value) is set by a small inline script before hydration, so nothing flickers.

## 7. Plain JavaScript, only on hot paths

`Map`/`Set` for repeated lookups, one loop instead of three, regular expressions outside loops, leave early, `toSorted()` instead of sorting what belongs to React.

Afterwards say what got faster, with the numbers before and after. If nothing measurable did, take the change out.
