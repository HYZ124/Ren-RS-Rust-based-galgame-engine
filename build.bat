@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "CARGO_TARGET_DIR=%CD%\target"
cargo build --locked --release || exit /b 1
copy /Y "target\release\rust-galgame-engine.exe" "rust-galgame-engine.exe" || exit /b 1
cargo build --locked --release --features creator || exit /b 1
copy /Y "target\release\rust-galgame-engine.exe" "creator.exe" || exit /b 1
