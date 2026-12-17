@echo off
setlocal enabledelayedexpansion
title SkyLyn-SC2 Alpha 10 - Quick View

set "ROOT=%~dp0"
set "SC2PATH=D:/Battle.net/StarCraft II"
set "MAP=Campaign\swarm\zchar01"
set "PROBE=%ROOT%host-probe\target\debug"

echo.
echo  ============================================================
echo   SkyLyn-SC2 Alpha 10  ^|  Quick View
echo  ============================================================
echo.
echo   NOTE: CN SC2 client cannot use SC2API (auth restriction).
echo   Working demos: Rust demo + all tests (no SC2 required).
echo   For Chinese instructions, choose [3] to open INFO.txt.
echo.

:MENU
echo  ------------------------------------------------------------
echo    [1] Rust deterministic demo (no SC2, fast)  ** RECOMMENDED
echo    [2] Run all tests (Rust 87 + Python 35)
echo    [3] Open Chinese instructions (INFO.txt)
echo    [4] Rebuild project (after env change / cache clean)
echo.
echo    [5] SC2 related (CN server unavailable: info/probes/attach)
echo    [0] Exit
echo  ------------------------------------------------------------
echo.
set /p "CH=  Select: "

if "%CH%"=="1" goto DEMO
if "%CH%"=="2" goto TESTS
if "%CH%"=="3" goto DOCS
if "%CH%"=="4" goto REBUILD
if "%CH%"=="5" goto SC2_MENU
if "%CH%"=="0" goto END
echo.
echo   [Invalid input] Try again.
goto MENU

:DEMO
echo.
echo  ===== [1] Rust deterministic demo =====
echo  Two actors move toward the target frame by frame (L0-L4 flow).
echo.
"%ROOT%target\debug\skylyn-sc2.exe"
echo.
pause
goto MENU

:TESTS
echo.
echo  ===== [2] Run all tests =====
echo.
echo  --- Rust tests ---
pushd "%ROOT%"
cargo test
echo.
echo  --- Python tests ---
python -m unittest discover -s tools -p "test_*.py" -v
popd
echo.
pause
goto MENU

:DOCS
echo.
echo  ===== [3] Open INFO.txt (Chinese) =====
start "" notepad "%ROOT%INFO.txt"
echo.
pause
goto MENU

:REBUILD
echo.
echo  ===== [4] Fix deps and rebuild =====
echo  Step 1/4: install patches (rustfmt fix + attach mode + readiness wait)
python "%ROOT%tools\fix_sc2_proto.py"
echo.
echo  Step 2/4: force rebuild rust-sc2 dependency (picks up patches)
pushd "%ROOT%host-probe"
cargo clean -p rust-sc2
popd
echo.
echo  Step 3/4: build root crate
pushd "%ROOT%"
cargo build
echo.
echo  Step 4/4: build host-probe
cargo build --manifest-path host-probe\Cargo.toml --bins
popd
echo.
echo   [Rebuild done, exit code %ERRORLEVEL%]
pause
goto MENU

:SC2_MENU
echo.
echo  ===== [5] SC2 related (CN server unavailable) =====
echo  CN SC2 cannot pass product auth via -listen, so these are unusable.
echo  Kept for future use with international client / Linux headless.
echo.
echo    [1] Read auth issue explanation (Chinese, opens INFO.txt)
echo    [2] Read-only probe (check connection)
echo    [3] supply-defense
echo    [4] workforce-defense
echo    [5] initial-defense
echo    [6] Attach mode (connect to an authorized -listen instance)
echo    [0] Back to main menu
echo.
set /p "PICK=  Select: "
if "%PICK%"=="1" goto DOCS
if "%PICK%"=="2" goto PROBE
if "%PICK%"=="3" goto DEFENSE_SUPPLY
if "%PICK%"=="4" goto DEFENSE_WORKFORCE
if "%PICK%"=="5" goto DEFENSE_INITIAL
if "%PICK%"=="6" goto ATTACH_MENU
if "%PICK%"=="0" goto MENU
echo   [Invalid input] Back to main menu.
goto MENU

:PROBE
echo.
echo  ===== Read-only probe =====
set SC2PATH=%SC2PATH%
"%PROBE%\skylyn-sc2-host-probe.exe" "%MAP%"
echo.
echo   [Probe done, exit code %ERRORLEVEL%]
pause
goto SC2_MENU

:DEFENSE_SUPPLY
echo.
echo  ===== supply-defense =====
set SC2PATH=%SC2PATH%
"%PROBE%\protoss-defense.exe" "%MAP%" --supply-defense
echo.
echo   [Done, exit code %ERRORLEVEL%]
pause
goto SC2_MENU

:DEFENSE_WORKFORCE
echo.
echo  ===== workforce-defense =====
set SC2PATH=%SC2PATH%
"%PROBE%\protoss-defense.exe" "%MAP%" --workforce-defense
echo.
echo   [Done, exit code %ERRORLEVEL%]
pause
goto SC2_MENU

:DEFENSE_INITIAL
echo.
echo  ===== initial-defense =====
set SC2PATH=%SC2PATH%
"%PROBE%\protoss-defense.exe" "%MAP%" --initial-defense
echo.
echo   [Done, exit code %ERRORLEVEL%]
pause
goto SC2_MENU

:ATTACH_MENU
echo.
echo  ===== Attach mode =====
echo  Connect to an external authorized -listen instance.
echo.
set /p "PORT=  Port (default 8168): "
if "%PORT%"=="" set "PORT=8168"
echo.
echo   Pick probe: 1=read-only 2=supply 3=workforce 4=initial
set /p "PICK=  Select: "
set "SC2_ATTACH_PORT=%PORT%"
if "%PICK%"=="1" goto ATTACH_PROBE
if "%PICK%"=="2" goto ATTACH_SUPPLY
if "%PICK%"=="3" goto ATTACH_WORKFORCE
if "%PICK%"=="4" goto ATTACH_INITIAL
echo   [Invalid input] Back.
set "SC2_ATTACH_PORT="
goto SC2_MENU

:ATTACH_PROBE
"%PROBE%\skylyn-sc2-host-probe.exe" "%MAP%"
goto ATTACH_DONE

:ATTACH_SUPPLY
"%PROBE%\protoss-defense.exe" "%MAP%" --supply-defense
goto ATTACH_DONE

:ATTACH_WORKFORCE
"%PROBE%\protoss-defense.exe" "%MAP%" --workforce-defense
goto ATTACH_DONE

:ATTACH_INITIAL
"%PROBE%\protoss-defense.exe" "%MAP%" --initial-defense
goto ATTACH_DONE

:ATTACH_DONE
set "SC2_ATTACH_PORT="
echo.
echo   [Probe done, exit code %ERRORLEVEL%]
pause
goto SC2_MENU

:END
echo.
echo  Bye.
endlocal
