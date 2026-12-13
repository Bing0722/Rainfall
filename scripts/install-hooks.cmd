@echo off
rem 以不修改执行策略的方式运行 install-hooks.ps1。
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-hooks.ps1" %*
endlocal
exit /b %ERRORLEVEL%
