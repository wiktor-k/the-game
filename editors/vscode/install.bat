@echo off
rem Builds the language server and the extension and installs both, over the
rem ones from last time, on Windows: the server with cargo, the extension in VS
rem Code (`code` on the PATH); Node.js, for its npm, first with winget if it's
rem missing.
cd /d "%~dp0"
rem A server that's running can't be written over, but it can be renamed; the
rem one renamed last time goes now, if it's stopped.
if not defined CARGO_HOME set "CARGO_HOME=%USERPROFILE%\.cargo"
del "%CARGO_HOME%\bin\script-lsp.old.exe" >nul 2>nul
ren "%CARGO_HOME%\bin\script-lsp.exe" script-lsp.old.exe >nul 2>nul
call cargo install --locked --force --path ..\..\lsp || exit /b 1
where npm >nul 2>nul
if errorlevel 1 winget install --id OpenJS.NodeJS.LTS --exact --accept-source-agreements --accept-package-agreements
rem Just installed, it's not on this window's PATH yet.
set "PATH=%PATH%;%ProgramFiles%\nodejs"
call npm install || exit /b 1
call npx vsce package --allow-missing-repository -o game-script.vsix || exit /b 1
call code --install-extension game-script.vsix --force
