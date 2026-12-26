@echo off
setlocal
chcp 65001 >nul
set "classes=HKCU\Software\Classes"
reg delete "%classes%\Directory\shell\SecureZip" /f >nul 2>nul
for %%e in (zip 7z rar 001) do reg delete "%classes%\SystemFileAssociations\.%%e\shell\SecureZip" /f >nul 2>nul
set "folder=%LOCALAPPDATA%\Programs\SecureZip"
if exist "%folder%\secure-zip.exe" del /q "%folder%\secure-zip.exe"
if exist "%folder%" rmdir "%folder%"
echo Secure Zip 제거를 마쳤습니다.
pause
