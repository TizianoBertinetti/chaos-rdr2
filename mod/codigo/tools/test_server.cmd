@echo off
rem Compiles and runs tools\test_server.cpp (needs Visual Studio Build Tools, the submodules and the Script Hook SDK)
setlocal
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -property installationPath`) do set "VS=%%i"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "OUT=%TEMP%\chaosmod_test_server"
if not exist "%OUT%" mkdir "%OUT%"
pushd "%~dp0.."
set "SDK=..\_sdk\rdr2_sdk"
cl /nologo /EHsc /std:c++20 /MT /W1 /bigobj /DNDEBUG /DWIN32_LEAN_AND_MEAN /DASIO_STANDALONE /D_WEBSOCKETPP_CPP11_INTERNAL_ /D_WEBSOCKETPP_CPP11_FUNCTIONAL_ /D_WIN32_WINNT=0x0A00 /I"%SDK%\inc" /Ithirdparty\asio\asio\include /Ithirdparty\websocketpp /Ithirdparty\rapidjson\include /Isrc /Fo"%OUT%\\" /Fe"%OUT%\test_server.exe" tools\test_server.cpp src\server.cpp src\Misc\config.cpp src\Misc\menu.cpp src\Effects\effect.cpp /link /DELAYLOAD:ScriptHookRDR2.dll "%SDK%\lib\ScriptHookRDR2.lib" delayimp.lib user32.lib || (popd & exit /b 1)
popd
rem The test writes ChaosMod\config.json in the current folder: run it in the build folder
pushd "%OUT%"
"%OUT%\test_server.exe"
set "RESULT=%ERRORLEVEL%"
popd
exit /b %RESULT%
