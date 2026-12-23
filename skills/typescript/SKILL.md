---
name: typescript
description: Make TypeScript errors go away by getting the types right, remove any, turn on strict mode, and model data well. Use for type errors, tsconfig, generics or JavaScript to TypeScript.
license: MIT
metadata:
  title: TypeScript
  group: code
  credit: Chuck
  hint: type errors, strict mode, no any
  files: tsconfig.json
  errors: error ts2, error ts7, error ts1
  when: typescript/tsconfig/tsc + error/errors/fix/strict/types/any/config/@broken/convert/generic/@better, type error/type errors, any types/all the any/get rid of any, strict mode + tsconfig/typescript/turn on, no any/without any/no anys/generics/type guard/union type/type this/tsconfig + function/type/types/properly/ts/error/this
---

# TypeScript

**An error is a question: which of the two is wrong, the type or the code?** `as any`, `as X`, `!` and `@ts-ignore` don't answer it, they switch off the light. In the end there should be fewer of them than before, not more.

## Many errors

`npx tsc --noEmit | tee /tmp/ts.txt | tail -1`; `grep -oE 'TS[0-9]+' /tmp/ts.txt | sort | uniq -c | sort -rn`; and per file. One wrong type at the root often makes a hundred: begin with the file the others import from. After each fix run it again.

The usual ones:

- **Possibly undefined**: really decide what happens then: return early, a default, an error. `noUncheckedIndexedAccess` finds the ones in arrays.
- **Not assignable**: read the *last* line of the message; it names the field. A literal that became `string`: `as const` or `satisfies`.
- **Property doesn't exist on a union**: narrow it: `"x" in v`, `v.kind === "a"`, `Array.isArray`, `instanceof`.
- **Missing types of a package**: `npm i -D @types/x`, or a `.d.ts` of ten lines with what is used.
- `catch (e)`: `unknown`; `e instanceof Error ? e.message : String(e)`.
- Module trouble: `"module": "nodenext"` for Node (imports with `.js`), `"moduleResolution": "bundler"` for Vite and the like.

## Types that help

- **Make wrong states impossible**: `{ status: "loading" } | { status: "error"; error: Error } | { status: "ok"; data: T }`, not three optional fields.
- All cases handled? `const _: never = x` in the `default` tells you when one is added.
- **At the border you know nothing**: JSON, forms, storage, environment are `unknown`. Check them with zod or valibot and take the type from the schema (`z.infer`). `JSON.parse(x) as User` is a lie.
- Derive instead of repeating: `Pick`, `Omit`, `ReturnType`, `typeof`, `keyof`.
- Generics when input and output belong together. If the signature needs explaining, it's too clever.
- `interface` or `type`, `enum` or union: as the project does it. New: unions of texts.

## strict, step by step

In one go only in small projects. Else: `strict: true`, the old files with `// @ts-expect-error TODO` made by a tool (`ts-migrate`), and a number in CI that may only fall. Or flag by flag: `noImplicitAny`, `strictNullChecks` (the one that finds real bugs), the rest.

## From JavaScript

`allowJs: true`, rename file by file from the leaves up, tests green after each. Behaviour doesn't change in the same commit. Bugs you find on the way: write them down, fix them separately, tell the user.

## In the end

`tsc --noEmit` clean, linter clean (`@typescript-eslint` with `no-floating-promises`: forgotten `await`), tests green, `git diff | grep -cE 'as any|@ts-|: any'` not higher than before. Say how many errors there were, what was a real bug among them.
