Unicode true
Target amd64-unicode
!include "LogicLib.nsh"
!include "x64.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SecureZip"
!define SHELL "Software\Classes"
!define PACKCLASS "{571219D4-88BB-44B5-AB77-B343CCCB439E}"
!define PACKVERB "${SHELL}\AllFilesystemObjects\shell\SecureZipPack"
Name "Secure Zip"
OutFile "..\dist\Secure-Zip-${VERSION}-Setup.exe"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetFont "Malgun Gothic" 9
BrandingText "Secure Zip ${VERSION}"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Korean.nlf"
AutoCloseWindow true
AllowSkipFiles off
ShowInstDetails nevershow
ShowUninstDetails nevershow
Page instfiles
UninstPage instfiles
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Secure Zip"
VIAddVersionKey "FileDescription" "Secure Zip 설치 및 업데이트"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Secure Zip"

Function .onInit
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\SecureZip"
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  ${If} $0 < 22000
    MessageBox MB_OK|MB_ICONSTOP "Windows 11 이상에서 실행해 주세요." /SD IDOK
    Abort
  ${EndIf}
  StrCpy $1 "설치"
  IfFileExists "$INSTDIR\secure-zip.exe" 0 +2
    StrCpy $1 "업데이트"
  MessageBox MB_OKCANCEL|MB_ICONQUESTION "Secure Zip ${VERSION} 버전을 $1하시겠습니까?$\r$\n$\r$\n현재 사용자 계정의 탐색기 우클릭 메뉴에 압축하기와 압축 풀기를 추가합니다." /SD IDOK IDOK +2
  Abort
FunctionEnd

!macro Verb CLASS ACTION TITLE
  WriteRegStr HKCU "${SHELL}\${CLASS}\shell\SecureZip" "" "${TITLE}"
  WriteRegStr HKCU "${SHELL}\${CLASS}\shell\SecureZip" "MultiSelectModel" "Single"
  WriteRegStr HKCU "${SHELL}\${CLASS}\shell\SecureZip\command" "" '"$INSTDIR\secure-zip.exe" --gui ${ACTION} "%1"'
!macroend

Section
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ClearErrors
  File /oname=secure-zip.new "..\target\x86_64-pc-windows-gnu\release\secure-zip.exe"
  IfErrors failed
  nsExec::Exec '"$SYSDIR\icacls.exe" "$INSTDIR\secure-zip.new" /grant "*S-1-15-2-1:(RX)"'
  Pop $0
  StrCmp $0 "0" 0 failed
  System::Call 'kernel32::MoveFileExW(w "$INSTDIR\secure-zip.new", w "$INSTDIR\secure-zip.exe", i 1) i.r0'
  StrCmp $0 "0" failed
  ClearErrors
  File /oname=THIRD-PARTY.txt "..\target\THIRD-PARTY.txt"
  File "..\README.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  DeleteRegKey HKCU "${SHELL}\Directory\shell\SecureZip"
  ClearErrors
  WriteRegStr HKCU "${SHELL}\CLSID\${PACKCLASS}\LocalServer32" "" '"$INSTDIR\secure-zip.exe" --gui shell-pack'
  WriteRegStr HKCU "${PACKVERB}" "" "안전하게 압축하기"
  WriteRegStr HKCU "${PACKVERB}" "MultiSelectModel" "Player"
  WriteRegStr HKCU "${PACKVERB}\DropTarget" "CLSID" "${PACKCLASS}"
  !insertmacro Verb "SystemFileAssociations\.zip" "extract" "안전하게 압축 풀기"
  !insertmacro Verb "SystemFileAssociations\.7z" "extract" "안전하게 압축 풀기"
  !insertmacro Verb "SystemFileAssociations\.rar" "extract" "안전하게 압축 풀기"
  !insertmacro Verb "SystemFileAssociations\.001" "extract" "안전하게 압축 풀기"
  WriteRegStr HKCU "${SHELL}\SystemFileAssociations\.001\shell\SecureZip" "AppliesTo" 'System.FileName:~>".7z.001"'
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "Secure Zip"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${APPKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
  IfErrors failed
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  MessageBox MB_OK|MB_ICONINFORMATION "Secure Zip 설치가 완료되었습니다.$\r$\n$\r$\n파일이나 폴더를 마우스 오른쪽 버튼으로 클릭하고 ‘추가 옵션 표시’를 선택하세요." /SD IDOK
  Goto done
failed:
  Delete "$INSTDIR\secure-zip.new"
  MessageBox MB_OK|MB_ICONSTOP "설치를 마치지 못했습니다. 압축 작업을 끝낸 뒤 디스크 공간을 확인하고 다시 실행해 주세요." /SD IDOK
  SetErrorLevel 1
  Abort
done:
SectionEnd

Function un.onInit
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\SecureZip"
  MessageBox MB_OKCANCEL|MB_ICONQUESTION "Secure Zip과 탐색기 메뉴를 제거하시겠습니까?" /SD IDOK IDOK +2
  Abort
FunctionEnd

Section "Uninstall"
  ClearErrors
  Delete "$INSTDIR\secure-zip.exe"
  IfErrors 0 removed
  MessageBox MB_OK|MB_ICONSTOP "압축 작업을 끝낸 뒤 다시 시도해 주세요." /SD IDOK
  SetErrorLevel 1
  Abort
removed:
  DeleteRegKey HKCU "${SHELL}\Directory\shell\SecureZip"
  DeleteRegKey HKCU "${PACKVERB}"
  DeleteRegKey HKCU "${SHELL}\CLSID\${PACKCLASS}"
  DeleteRegKey HKCU "${SHELL}\SystemFileAssociations\.zip\shell\SecureZip"
  DeleteRegKey HKCU "${SHELL}\SystemFileAssociations\.7z\shell\SecureZip"
  DeleteRegKey HKCU "${SHELL}\SystemFileAssociations\.rar\shell\SecureZip"
  DeleteRegKey HKCU "${SHELL}\SystemFileAssociations\.001\shell\SecureZip"
  DeleteRegKey HKCU "${APPKEY}"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
