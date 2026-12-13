@echo off
rem 以不修改执行策略的方式运行 release.ps1，供命令行与编码代理直接调用。
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0release.ps1" %*
endlocal
exit /b %ERRORLEVEL%
