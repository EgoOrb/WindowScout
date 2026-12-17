@echo off
setlocal
cd /d "%~dp0"
set "CARGO_TARGET_DIR=%CD%\target\portable"
cargo build --locked --release --features portable || exit /b 1
if not exist dist\WindowScout mkdir dist\WindowScout
robocopy "%CARGO_TARGET_DIR%\release" dist\WindowScout /E /XD build deps examples incremental .fingerprint /XF *.d *.pdb .cargo-lock .windows-reactor-setup.lock
if errorlevel 8 exit /b 1
copy /Y WindowScout.ico dist\WindowScout\WindowScout.ico >nul
echo Built dist\WindowScout\windowscout.exe
exit /b 0
