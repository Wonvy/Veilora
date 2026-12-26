@echo off
cd /d "%~dp0"
where node >nul 2>nul || (echo Node.js 24 or newer is required: https://nodejs.org & pause & exit /b 1)
if not exist node_modules call npm ci || (pause & exit /b 1)
if not exist web\dist call npm run build || (pause & exit /b 1)
start "" /b cmd /c "timeout /t 3 >nul & start http://localhost:5210"
node server\src\main.ts
pause
