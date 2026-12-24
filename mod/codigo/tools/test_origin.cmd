@echo off
rem Compiles and runs tools\test_origin.cpp (needs Visual Studio Build Tools and the submodules)
setlocal
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -property installationPath`) do set "VS=%%i"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "OUT=%TEMP%\chaosmod_test_origin"
if not exist "%OUT%" mkdir "%OUT%"
pushd "%~dp0.."
cl /nologo /EHsc /std:c++20 /MT /W1 /DASIO_STANDALONE /D_WEBSOCKETPP_CPP11_INTERNAL_ /D_WEBSOCKETPP_CPP11_FUNCTIONAL_ /D_WIN32_WINNT=0x0A00 /Ithirdparty\asio\asio\include /Ithirdparty\websocketpp /Fo"%OUT%\\" /Fe"%OUT%\test_origin.exe" tools\test_origin.cpp || (popd & exit /b 1)
popd
"%OUT%\test_origin.exe"
