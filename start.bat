@echo off
cd /d "%~dp0"
where node >nul 2>nul || (echo Node.js 24 or newer is required: https://nodejs.org & pause & exit /b 1)
where cargo >nul 2>nul || (echo Rust is required: https://rustup.rs & pause & exit /b 1)
if not exist node_modules call npm ci || (pause & exit /b 1)
if not exist web\dist\index.html call npm run build || (pause & exit /b 1)
cargo build --release -p veilora-server || (pause & exit /b 1)
start "" /b cmd /c "timeout /t 2 >nul & start http://localhost:5210"
target\release\veilora-server.exe
pause
