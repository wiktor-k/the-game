@echo off
rem Builds the extension and installs it in VS Code (`code` on the PATH), on
rem Windows; Node.js, for its npm, first with winget if it's missing.
cd /d "%~dp0"
where npm >nul 2>nul
if errorlevel 1 winget install --id OpenJS.NodeJS.LTS --exact --accept-source-agreements --accept-package-agreements
rem Just installed, it's not on this window's PATH yet.
set "PATH=%PATH%;%ProgramFiles%\nodejs"
call npm install || exit /b 1
call npx vsce package --allow-missing-repository -o game-script.vsix || exit /b 1
call code --install-extension game-script.vsix
