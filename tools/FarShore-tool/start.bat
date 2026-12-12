@echo off
chcp 65001 >nul 2>nul
cd /d "%~dp0"
title FarShore-tool 本机编译服务
echo.
echo   FarShore-tool 本机编译服务
echo   地址: http://127.0.0.1:8787/
echo   停止: Ctrl+C 或直接关闭本窗口
echo.

rem 端口已有服务时不要重复启动，直接打开页面
netstat -ano | findstr /c:":8787" | findstr /c:"LISTENING" >nul 2>nul
if not errorlevel 1 goto ALREADY

where python >nul 2>nul
if errorlevel 1 goto NOPY

python serve.py
set RC=%errorlevel%
echo.
if "%RC%"=="0" goto NORMAL
echo   [服务异常退出] 退出码 %RC%
echo   请把上方报错内容截图发给我。
echo.
pause
exit /b %RC%

:NORMAL
echo   服务已停止。
echo.
pause
exit /b 0

:ALREADY
echo   8787 端口已有服务在运行，直接打开页面。
start "" "http://127.0.0.1:8787/"
echo.
pause
exit /b 0

:NOPY
echo   [错误] 未找到 python 命令，请安装 Python 3 后重试。
echo.
pause
exit /b 1
