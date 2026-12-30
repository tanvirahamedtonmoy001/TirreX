@echo off
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Install Rust first: https://rustup.rs & pause & exit /b 1)
cargo build --release --locked -p tirrex-shell || (pause & exit /b 1)
findstr /i /m "libgcc_s libwinpthread libstdc vcruntime140 msvcp140" "target\release\TirreX.exe" >nul && echo Warning: TirreX.exe needs a file beside it. Please report this.
copy /y "target\release\TirreX.exe" "TirreX-Setup.exe" >nul || (pause & exit /b 1)

rem With a code-signing certificate in Windows or on its token: set TIRREX_SIGN to its thumbprint.
if not defined TIRREX_SIGN goto done
signtool sign /sha1 %TIRREX_SIGN% /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 "TirreX-Setup.exe" || (echo It could not be signed. & pause & exit /b 1)
:done
echo.
echo Done: TirreX-Setup.exe
echo Open it and click Install. After that this folder can be deleted.
pause
