@echo off
chcp 65001 >nul
title Rust Galgame Engine
python -c "import os; os.chdir(r'D:\rust galgame engine')" 2>nul
cd /d "D:\rust galgame engine"
cargo run --release
pause
