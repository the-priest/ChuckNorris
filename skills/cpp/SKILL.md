---
name: cpp
description: Find crashes and undefined behaviour in C and C++, set up CMake, and write modern, safe code. Use for segfaults, memory errors, linker trouble or C/C++ projects.
license: MIT
metadata:
  title: C and C++
  group: code
  credit: Chuck
  hint: segfaults, sanitizers, CMake
  files: cmakelists.txt, meson.build
  errors: undefined reference to, segmentation fault (core dumped), addresssanitizer
  when: cpp/cmake/valgrind/undefined behaviour/undefined behavior/clang/gcc/makefile/linker error/undefined reference/memory leak in c, c code/c program/in c/c library/in cpp + @check/@make/@broken/segfaults/undefined/leak/fix, cmake + set up/project/error/@broken
---

# C and C++

## It crashes, or does odd things

Don't read, **let the tools find it**. Build with

`-g -O1 -fno-omit-frame-pointer -fsanitize=address,undefined -Wall -Wextra -Wpedantic -Wshadow -Wconversion`

and run the case. AddressSanitizer names the line of the wrong access, and the line where the memory was freed. Then:

- Threads: `-fsanitize=thread` (not together with address). Reading uninitialised memory: `valgrind` or MemorySanitizer (clang).
- Leaks: `ASAN_OPTIONS=detect_leaks=1`, or `valgrind --leak-check=full`.
- A core dump: `coredumpctl gdb`, then `bt full`, `frame 3`, `p x`. Without symbols it's guessing.
- "Only with -O2": undefined behaviour nearly for sure, not the compiler. The sanitizers find it.
- Hard to hit: `rr record`, then backwards with `reverse-continue` to the place where the value went wrong.

The crash is often far from the mistake: who wrote there **before**?

## The usual suspects

Out of bounds and off by one; iterators and references into a `vector` that grew; `string_view` or `span` of something temporary; returned address of a local; freed twice; signed overflow; `unsigned` going below zero in a loop (`size() - 1`); `memcpy` over objects that aren't plain; missing virtual destructor; `==` with floats; uninitialised members; `printf` with the wrong type; `strncpy` without an end; a lambda that outlives what it captured by reference; order of static initialisation.

## Modern C++

- **Who owns it?** Values and containers first, `unique_ptr` when needed, `shared_ptr` rarely. No `new`/`delete` in ordinary code. RAII for files, locks, handles. Rule of zero.
- `const`, `constexpr`, `enum class`, `[[nodiscard]]`, `override`, `explicit`. `std::span`, `string_view` as parameters. `optional`, `variant`, `expected` instead of magic values.
- Functions small, templates only when they earn it. Concepts instead of `enable_if`.

**C**: sizes always along with pointers, `snprintf`, one place to clean up (`goto out`), check each return value, `size_t` with care, `static` for everything that isn't public.

## CMake

```cmake
cmake_minimum_required(VERSION 3.25)
project(app LANGUAGES CXX)
add_library(core src/core.cpp)
target_include_directories(core PUBLIC include)
target_compile_features(core PUBLIC cxx_std_20)
add_executable(app src/main.cpp)
target_link_libraries(app PRIVATE core)
enable_testing()
```

Everything per **target**, no global `include_directories` or flags. `CMakePresets.json` with debug, asan and release. `CMAKE_EXPORT_COMPILE_COMMANDS=ON` for the editor. Packages: `find_package`, `FetchContent` with a fixed hash, vcpkg or Conan. `cmake -B build -G Ninja && cmake --build build && ctest --test-dir build --output-on-failure`.

**Undefined reference**: a source not in the target, library missing or in the wrong order, `extern "C"` forgotten, a template defined in the .cpp, another ABI: `nm -C lib.a | grep name`.

Done when the tests run clean with both sanitizers, no new warnings, `clang-tidy` looked at, and there is a test for the bug.
