@echo off
setlocal enabledelayedexpansion
title SkyLyn-SC2 Beta 1.0 RC9 - Quick View

set "ROOT=%~dp0"
set "SC2PATH=D:/Battle.net/StarCraft II"
set "MAP=LadderTest/AutomatonLE"
set "REL=%ROOT%host-probe\target\release"
set "DBG=%ROOT%host-probe\target\debug"
set "LOGS=%ROOT%runs"
if not exist "%LOGS%" mkdir "%LOGS%"

echo.
echo  ============================================================
echo   SkyLyn-SC2 Beta 1.0 RC9  ^|  Quick View
echo  ============================================================
echo.
echo   NOTE: CN Battle.net SC2 works via ATTACH mode (map_data).
echo   For Chinese instructions, choose [9] to open INFO.txt.
echo.

:MENU
echo  ------------------------------------------------------------
echo    [1] Autonomous Protoss vs Protoss (ATTACH - MAIN TEST)
echo    [2] Rust deterministic demo (no SC2, fast)
echo    [3] Run all Rust tests (no SC2)
echo    [4] Other protoss probes (economy/build/defense/military)
echo    [5] Attach protocol verify (Ping/CreateGame/Join/Step)
echo.
echo    [6] Open log folder (runs)
echo    [7] RC9 full-match Medium / Harder matrix
echo.
echo    [8] Rebuild (release)   [9] Chinese instructions (INFO.txt)
echo    [0] Exit
echo  ------------------------------------------------------------
echo.
set /p "CH=  Select: "

if "%CH%"=="1" goto PVP
if "%CH%"=="2" goto DEMO
if "%CH%"=="3" goto TESTS
if "%CH%"=="4" goto PROBES
if "%CH%"=="5" goto VERIFY
if "%CH%"=="6" goto LOGS
if "%CH%"=="7" goto MATRIX
if "%CH%"=="8" goto REBUILD
if "%CH%"=="9" goto DOCS
if "%CH%"=="0" goto END
echo.
echo   [Invalid input] Try again.
goto MENU

:PVP
echo.
echo  ===== [1] Protoss vs Protoss Computer (ATTACH) =====
echo  PREREQUISITE: Start SC2 from Battle.net with these launch
echo    options on the game shortcut / client:
echo    -listen 127.0.0.1 -port 5000 -launch -uid s2_cn
echo  Then wait until the client is fully logged in, come back here.
echo.
set /p "PORT=  Attach port (default 5000): "
if "%PORT%"=="" set "PORT=5000"
set /p "DIFF=  Computer difficulty [veryeasy/easy/medium/hard/harder/veryhard] (default medium): "
if "%DIFF%"=="" set "DIFF=medium"
echo.
echo   Using: port=%PORT% difficulty=%DIFF% map=%MAP%
echo   map_data mode ON, gap 6s before JoinGame.
echo.
if not exist "%REL%\protoss-match.exe" (
  echo   [ERROR] protoss-match.exe not found. Choose [8] to rebuild first.
  pause
  goto MENU
)
python "%ROOT%tools\check_binary_version.py" "%REL%\protoss-match.exe" >nul
if errorlevel 1 (
  echo   [ERROR] Stale or invalid match binary. Choose [8] to rebuild.
  pause
  goto MENU
)

set "SC2PATH=%SC2PATH%"
set "SC2_ATTACH_PORT=%PORT%"
set "SC2_ATTACH_MAP_DATA=1"
set "SC2_ATTACH_GAP=6"
echo.
echo   Log file will be saved under: %LOGS%
python "%ROOT%tools\run_match.py" --logs "%LOGS%" --exe "%REL%\protoss-match.exe" --map "%MAP%" --difficulty "%DIFF%"
set "MATCH_EXIT=!ERRORLEVEL!"
echo   Match process exit: !MATCH_EXIT!
set "SC2_ATTACH_PORT="
set "SC2_ATTACH_MAP_DATA="
set "SC2_ATTACH_GAP="
echo.
echo   The external Battle.net client was NOT killed by this bot.
echo   Latest log path is in: %LOGS%\LAST_LOG.txt
pause
goto MENU

:DEMO
echo.
echo  ===== [2] Rust deterministic demo =====
"%ROOT%target\debug\skylyn-sc2.exe"
echo.
pause
goto MENU

:TESTS
echo.
echo  ===== [3] Run all Rust tests =====
pushd "%ROOT%"
cargo test
popd
echo.
echo   [exit code %ERRORLEVEL%]
pause
goto MENU

:PROBES
echo.
echo  ===== [4] Other protoss probes (ATTACH) =====
echo  These also need the Battle.net client in attach mode.
echo.
echo    [1] protoss-slice      (train one Probe)
echo    [2] protoss-economy    (mining + one Probe)
echo    [3] protoss-construction (mining + one Pylon)
echo    [4] protoss-defense    (supply-defense: full opening + defense)
echo    [5] protoss-military   (initial-military)
echo    [0] Back
echo.
set /p "PICK=  Select: "
if "%PICK%"=="0" goto MENU
set /p "PORT=  Attach port (default 5000): "
if "%PORT%"=="" set "PORT=5000"
set "SC2PATH=%SC2PATH%"
set "SC2_ATTACH_PORT=%PORT%"
set "SC2_ATTACH_MAP_DATA=1"
set "SC2_ATTACH_GAP=6"
if "%PICK%"=="1" "%REL%\protoss-slice.exe" "%MAP%" --train-probe 2>&1 | python "%ROOT%tools\tee_log.py" "%LOGS%" probe-slice
if "%PICK%"=="2" "%REL%\protoss-economy.exe" "%MAP%" --initial-economy 2>&1 | python "%ROOT%tools\tee_log.py" "%LOGS%" probe-economy
if "%PICK%"=="3" "%REL%\protoss-construction.exe" "%MAP%" --initial-construction 2>&1 | python "%ROOT%tools\tee_log.py" "%LOGS%" probe-construction
if "%PICK%"=="4" "%REL%\protoss-defense.exe" "%MAP%" --supply-defense 2>&1 | python "%ROOT%tools\tee_log.py" "%LOGS%" probe-defense
if "%PICK%"=="5" "%REL%\protoss-military.exe" "%MAP%" --initial-military 2>&1 | python "%ROOT%tools\tee_log.py" "%LOGS%" probe-military
set "SC2_ATTACH_PORT="
set "SC2_ATTACH_MAP_DATA="
set "SC2_ATTACH_GAP="
echo.
echo   [Probe done, exit code %ERRORLEVEL%]
pause
goto MENU

:VERIFY
echo.
echo  ===== [5] Attach protocol verify =====
echo  Ping -^> CreateGame(map_data) -^> JoinGame -^> Observation -^> Step
echo  This checks the protocol only, no SkyLyn combat logic.
echo.
set /p "PORT=  Attach port (default 5000): "
if "%PORT%"=="" set "PORT=5000"
set /p "STEPS=  Steps (default 1000): "
if "%STEPS%"=="" set "STEPS=1000"
set "SC2PATH=%SC2PATH%"
set "SC2_ATTACH_PORT=%PORT%"
set "SC2_VERIFY_STEPS=%STEPS%"
set "SC2_VERIFY_MAP=%SC2PATH%/Maps/LadderTest/AutomatonLE.SC2Map"
if not exist "%REL%\attach-verify.exe" (
  echo   [ERROR] attach-verify.exe not found. Choose [8] to rebuild.
  pause
  goto MENU
)
"%REL%\attach-verify.exe" 2>&1 | python "%ROOT%tools\tee_log.py" "%LOGS%" attach-verify
set "SC2_ATTACH_PORT="
set "SC2_VERIFY_STEPS="
set "SC2_VERIFY_MAP="
echo.
echo   Latest log path is in: %LOGS%\LAST_LOG.txt
pause
goto MENU

:MATRIX
echo.
echo  ===== [7] RC9 full-match acceptance matrix =====
echo  Uses the same built RC9 executable and map for Medium and Harder.
echo  Keep the external SC2 client ready in attach mode.
echo  All attempted and unattempted matches are recorded; no automatic retries.
if not exist "%REL%\protoss-match.exe" (
  echo   [ERROR] protoss-match.exe not found. Choose [8] to rebuild first.
  pause
  goto MENU
)
set "PORT="
set "REPEATS="
set /p "PORT=  Attach port (default 5000): "
if "%PORT%"=="" set "PORT=5000"
set /p "REPEATS=  Repeats per difficulty (default 3): "
if "%REPEATS%"=="" set "REPEATS=3"
set "SC2PATH=%SC2PATH%"
set "SC2_ATTACH_PORT=%PORT%"
set "SC2_ATTACH_MAP_DATA=1"
set "SC2_ATTACH_GAP=6"
python "%ROOT%tools\acceptance_rc9.py" --exe "%REL%\protoss-match.exe" --map "%MAP%" --repeats "%REPEATS%"
set "MATRIX_EXIT=!ERRORLEVEL!"
set "SC2_ATTACH_PORT="
set "SC2_ATTACH_MAP_DATA="
set "SC2_ATTACH_GAP="
echo.
echo   Matrix acceptance exit: !MATRIX_EXIT!
echo   Review the printed manifest.json path for evidence and all attempts.
pause
goto MENU

:REBUILD
echo.
echo  ===== [8] Rebuild (release) =====
echo  Python tests + locked core tests + native build + fresh receipt
pushd "%ROOT%"
python tools\match_preflight.py --build
if errorlevel 1 goto BUILDFAIL
popd
echo  Build receipt verified
echo.
echo   [Rebuild done, exit code %ERRORLEVEL%]
pause
goto MENU

:BUILDFAIL
popd
echo [ERROR] Build failed; do not run a stale executable.
pause
goto MENU

:LOGS
echo.
echo  ===== [6] Open log folder =====
echo  Real-run logs are the match-* / probe-* / attach-verify-* .log files.
echo  runs\LAST_LOG.txt always points to the most recent one.
start "" explorer "%LOGS%"
echo.
pause
goto MENU

:DOCS
echo.
echo  ===== [9] Open INFO.txt (Chinese) =====
start "" notepad "%ROOT%INFO.txt"
echo.
pause
goto MENU

:END
echo.
echo  Bye.
endlocal
