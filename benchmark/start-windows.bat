@echo off
rem Double-click: opens the benchmark in your browser.
cd /d "%~dp0"
where py >nul 2>nul && (set PY=py -3) || (set PY=python)
%PY% -c "import sys; sys.exit(sys.version_info < (3, 9))" >nul 2>nul
if errorlevel 1 (
  echo.
  echo   Python 3.9 or newer is needed. Get it with:  winget install Python.Python.3.12
  echo   or from https://www.python.org/downloads/ ^(tick "Add python.exe to PATH"^), then double-click this again.
  echo.
  pause
  exit /b 1
)
%PY% bench.py %*
if errorlevel 1 pause
