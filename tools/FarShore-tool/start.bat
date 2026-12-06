@echo off
chcp 65001 >nul 2>nul
cd /d "%~dp0"
echo.
echo   FarShore-tool - starting local compile service...
echo   URL: http://127.0.0.1:8787/
echo   Press Ctrl+C to stop.
echo.
where python >nul 2>nul
if errorlevel 1 (
  py -3 serve.py
) else (
  python serve.py
)
echo.
echo   Service stopped.
pause
