---
name: python-project
description: Set up or repair a Python project the way it's done today (uv, pyproject, ruff, types, pytest) and untangle environments and versions. Use for venv, pip and packaging trouble.
license: MIT
metadata:
  title: Python projects
  group: code
  credit: Chuck
  hint: uv, venv, pip trouble, packaging
  files: pyproject.toml, setup.py, requirements.txt
  errors: externally-managed-environment, no matching distribution found, resolutionimpossible
  when: python + project/set up/new/package/venv/environment/virtualenv/type hints/lint/structure/best practice/pip/publish/script into, pip/venv/virtualenv/virtual environment/conda/poetry/uv/pyenv + @broken/conflict/conflicts/dependency/install/error/set up/environment, pyproject, externally managed, modulenotfounderror/no module named
---

# Python projects

Follow what the project already uses. Poetry, pip-tools or conda that work stay. For something new:

```bash
uv init --package myapp && cd myapp      # pyproject.toml, src/myapp, git
uv add httpx; uv add --dev pytest ruff pyright
uv run pytest; uv run ruff check --fix; uv run ruff format; uv run pyright
```

`uv` missing: `pipx install uv` or the system's package. Code in `src/<name>/`, tests in `tests/`. `requires-python` honest. **`uv.lock` belongs in git** for programs; libraries give ranges, not exact versions. Command line programs: `[project.scripts]`, then `uvx --from . myapp`. A single script: dependencies on top (`# /// script`), started with `uv run x.py`.

## Trouble with environments

First: which Python is it?

```bash
type -a python python3 pip; python -c 'import sys; print(sys.executable, sys.version)'; python -m pip --version; ls -d .venv venv 2>/dev/null
```

- **`externally-managed-environment`**: right so. A venv or `pipx` for programs. Never `--break-system-packages`, never `sudo pip`: the system's own tools depend on that Python.
- **`No module named X`** though it's installed: another Python. Always `python -m pip`. Or a file of one's own is called like the module (`random.py`, `email.py`), or the name differs (`cv2` is `opencv-python`, `yaml` is `PyYAML`): look it up, don't guess.
- **Versions that exclude each other**: read who wants what (`uv tree --invert --package X`, `pip check`). Loosen the narrow pin, take the newer one of the package that holds back. In the end `override-dependencies`, with a comment why.
- **Has to be compiled and fails**: no wheel for this Python (often a brand-new version). Python one version older (`uv python pin 3.13`) is quicker than compilers.
- **venv broken** after a system update or a move: delete it and make it again from the lock file. It holds nothing of value, but look: is somebody's own file in there?
- Notebook sees other packages: the kernel is another one: `uv add --dev ipykernel`.

## The code

- Types on everything others call; `dataclass` or pydantic where data comes from outside; `pathlib`; `with` for all that has to be closed; `logging` instead of `print` in libraries.
- Classic traps: `def f(x=[])`, `except:` that swallows everything, `is` with numbers and texts, times without a zone, changing a list while going over it, reading files without `encoding="utf-8"`.
- `asyncio`: nothing that blocks in it (`requests`, `time.sleep`); keep the tasks you start; `TaskGroup`.
- Slow: `py-spy top`, `cProfile`; then a better algorithm, numpy/polars; threads for waiting, processes for computing.

## Give it to others

`uv build`, then install the wheel in an empty environment and start it there: files that are missing in it show up only so. `uv publish` with trusted publishing from CI, first to TestPyPI. A name is taken for ever: ask before.

Done when a fresh clone runs with `uv sync && uv run pytest`.
