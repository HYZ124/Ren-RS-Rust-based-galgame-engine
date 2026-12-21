@echo off
cd /d "%~dp0"
rust-galgame-engine.exe
if errorlevel 1 pause
