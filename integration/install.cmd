@echo off
setlocal
chcp 65001 >nul
set "folder=%LOCALAPPDATA%\Programs\SecureZip"
set "exe=%folder%\secure-zip.exe"
set "classes=HKCU\Software\Classes"
if not exist "%folder%" mkdir "%folder%" || goto failed
copy /Y "%~dp0secure-zip.exe" "%exe%" >nul || goto failed
icacls "%exe%" /grant "*S-1-15-2-1:(RX)" >nul || goto failed
reg delete "%classes%\Directory\shell\SecureZip" /f >nul 2>nul
set "clsid={571219D4-88BB-44B5-AB77-B343CCCB439E}"
set "key=%classes%\AllFilesystemObjects\shell\SecureZipPack"
reg add "%classes%\CLSID\%clsid%\LocalServer32" /ve /d "\"%exe%\" --gui shell-pack" /f >nul || goto failed
reg add "%key%" /ve /d "안전하게 압축하기" /f >nul || goto failed
reg add "%key%" /v MultiSelectModel /d Player /f >nul || goto failed
reg add "%key%\DropTarget" /v CLSID /d "%clsid%" /f >nul || goto failed
for %%e in (zip 7z rar 001) do (
    call :verb "SystemFileAssociations\.%%e" extract "안전하게 압축 풀기" || goto failed
)
reg add "%classes%\SystemFileAssociations\.001\shell\SecureZip" /v AppliesTo /d "System.FileName:~>\".7z.001\"" /f >nul || goto failed
echo 설치를 마쳤습니다. 탐색기에서 우클릭 후 추가 옵션 표시를 선택하세요.
pause
exit /b 0
:verb
set "key=%classes%\%~1\shell\SecureZip"
reg add "%key%" /ve /d "%~3" /f >nul || exit /b 1
reg add "%key%" /v MultiSelectModel /d Single /f >nul || exit /b 1
reg add "%key%\command" /ve /d "\"%exe%\" --gui %~2 \"%%1\"" /f >nul || exit /b 1
exit /b 0
:failed
echo 설치하지 못했습니다. 폴더 권한을 확인하세요.
pause
exit /b 1
