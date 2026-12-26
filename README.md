# Secure Zip

| Secure Zip 0.2.0 다운로드 | 설치 파일 | 지원 환경 |
| --- | --- | --- |
| [**Windows 11용 다운로드**](https://github.com/Junyoung1201/secure-zip/releases/download/v0.2.0/Secure-Zip-0.2.0-Setup.exe) | EXE | 탐색기 · x64 |
| [**Linux Ubuntu 26.04 LTS용 다운로드**](https://github.com/Junyoung1201/secure-zip/releases/download/v0.2.0/secure-zip-ubuntu_0.2.0_amd64.deb) | DEB | 파일(Nautilus) · amd64 |
| [**Linux Ubuntu 24.04 LTS용 다운로드**](https://github.com/Junyoung1201/secure-zip/releases/download/v0.2.0/secure-zip-ubuntu_0.2.0_amd64.deb) | DEB | 파일(Nautilus) · amd64 |
| [**Linux Mint 22.3 Cinnamon용 다운로드**](https://github.com/Junyoung1201/secure-zip/releases/download/v0.2.0/secure-zip-mint_0.2.0_amd64.deb) | DEB | Nemo · amd64 |

[리눅스 통합 설치 파일 받기](https://github.com/Junyoung1201/secure-zip/releases/download/v0.2.0/secure-zip-linux_0.2.0_amd64.tar.gz) · [SHA-256 체크섬](https://github.com/Junyoung1201/secure-zip/releases/download/v0.2.0/SHA256SUMS) · [모든 릴리스](https://github.com/Junyoung1201/secure-zip/releases)

파일 관리자에서 폴더나 압축 파일을 우클릭해 ZIP, 7z, RAR을 만들거나 격리된 환경에서 풀 수 있습니다. 별도 메인 창이나 상주 서비스가 없습니다.

## 리눅스 설치와 업데이트

**DEB 파일을 받았다면** 다운로드한 파일을 마우스 오른쪽 버튼으로 클릭하고 소프트웨어 설치 프로그램으로 여세요. **설치**를 누르고 로그인 암호를 입력한 뒤 로그아웃했다가 다시 로그인하세요. Ubuntu 24.04와 26.04는 같은 설치 파일을 사용합니다.

**리눅스 통합 설치 파일을 받았다면** 아래 순서대로 진행하세요. 설치 스크립트가 운영체제에 맞는 패키지를 선택합니다.

1. `secure-zip-linux_0.2.0_amd64.tar.gz`를 우클릭해 압축을 풀고 `Secure-Zip-0.2.0` 폴더를 여세요. GitHub의 소스 코드 압축 파일에는 설치에 필요한 `dist` 폴더가 포함되지 않습니다.
2. `install.sh`가 보이는 폴더의 빈 곳에서 마우스 오른쪽 버튼을 클릭하고 **터미널에서 열기**를 선택하세요.
3. 아래 한 줄을 붙여 넣고 Enter를 누르세요.

```sh
bash install.sh
```

4. 암호를 요청하면 컴퓨터 로그인 암호를 입력한 뒤 Enter를 누르세요. 입력하는 동안 글자가 보이지 않아도 정상입니다. 설치에 필요한 프로그램은 자동으로 내려받으므로 처음에는 인터넷 연결이 필요할 수 있습니다.
5. 설치가 완료되면 로그아웃한 뒤 다시 로그인하세요. 파일 관리자에서 폴더나 압축 파일을 우클릭해 보세요.

새 버전도 새로 받은 폴더에서 같은 방법으로 설치합니다. 이전 버전을 따로 지울 필요가 없습니다. 설치된 버전이 같거나 더 최신이면 변경하지 않습니다. 설치 스크립트는 함께 들어 있는 `dist` 폴더를 사용하며 온라인에서 새 버전을 검색하지 않습니다. 삭제하려면 터미널에서 `sudo apt remove secure-zip`을 실행하세요.

## Windows 11 설치와 업데이트

1. **Secure-Zip-0.2.0-Setup.exe**를 두 번 클릭하고 확인을 누르세요. 압축을 따로 풀거나 관리자 권한을 얻을 필요가 없습니다.
2. 탐색기에서 폴더나 압축 파일을 마우스 오른쪽 버튼으로 클릭하고 **추가 옵션 표시**를 선택하세요.
3. 업데이트하려면 진행 중인 압축 작업을 마친 뒤 새 설치 파일을 실행하세요. 제거하려면 **설정 → 앱 → 설치된 앱 → Secure Zip → 제거**를 선택하세요.

Windows 11 x64용입니다. 설치 파일은 코드 서명되지 않아 Windows에서 경고가 표시될 수 있습니다. 기본 Windows PowerShell과 Windows Forms를 사용합니다.

## 사용

- 폴더 우클릭 → **안전하게 압축하기** → ZIP, 7z, RAR 중 선택합니다. 암호 설정을 켜면 같은 암호를 두 번 입력해야 합니다. ZIP은 AES-256으로 파일 내용을 보호하나 파일명은 보입니다. 7z와 RAR5는 암호를 설정하면 헤더도 암호화합니다. 빈 폴더만 있는 ZIP에는 암호를 설정할 수 없습니다.
- 7z에서 **분할 압축**을 선택하면 각 조각의 최대 크기를 1~32,768 MiB로 정할 수 있습니다. 마지막 조각은 더 작을 수 있습니다. 조각은 999개까지 지원합니다. 전체 7z를 만든 후 분할하므로 작업 중 압축본 크기의 두 배 정도 여유 공간이 필요합니다.
- ZIP, 7z, RAR 또는 첫 번째 7z 조각을 우클릭해 **안전하게 압축 풀기**를 선택합니다. 분할 파일은 모두 같은 폴더에 두세요. 암호가 필요할 때만 입력 창이 뜹니다. 성공 시 별도 알림이 없으며 오류가 나면 메시지를 표시합니다.
- 결과는 원본과 같은 위치에 생성합니다. 예를 들어 `여행.zip`은 `여행/` 안으로 풀립니다. 같은 이름이 있으면 `여행 (2)/`처럼 새 이름을 사용합니다. 압축 시 선택한 폴더의 내용부터 보관하므로 다시 풀어도 폴더가 한 겹 더 생기지 않습니다.

## 보안 범위와 제한

압축을 풀 때만 격리 프로세스를 사용합니다. 암호와 압축 데이터는 파이프로 전달합니다. 압축 해제기는 대상 폴더 경로를 받지 않습니다. 본 프로세스가 작업자의 출력을 다시 검사하고 임시 폴더에 일반 파일과 디렉터리만 생성합니다. 모든 검사가 끝나고 작업자가 정상 종료하면 결과 이름으로 이동합니다. 실패하면 임시 폴더를 정리합니다. 강제 종료나 전원 차단 시 임시 파일이 남을 수 있습니다.

- Linux는 seccomp 시스템 호출 허용 목록을 적용해 파일 열기, 네트워크 및 별도 프로세스 생성을 차단합니다. Windows는 추가 권한 없는 일회성 AppContainer와 Job Object를 사용합니다. 격리 설정이 실패하면 작업을 중단합니다.
- 부모 디렉터리 참조, 절대 경로, Windows 예약 이름, 중복 경로와 이름 충돌을 거부합니다. 링크와 장치 파일을 복원하지 않습니다. Linux에서는 실행 권한을 부여하지 않습니다. Windows에서 인터넷 출처 표시가 있는 압축 파일은 결과 파일에도 인터넷 영역 표시를 씁니다.
- ZIP64를 지원하며 전체 바이트 수에 고정된 32 GiB 상한이 없습니다. 해제 전 대상 드라이브에서 사용 가능한 공간과 예상 크기를 비교합니다. 256 MiB를 남길 수 없으면 “디스크 용량이 부족합니다.”라고 표시하고 중단합니다. 작업 중에도 여유 공간과 실제 출력량을 확인합니다. 파일시스템의 개별 파일 크기 제한은 그대로 적용됩니다.
- 해제 진행량이 15분 동안 1 MiB 미만이면 작업을 중단합니다. 정상적으로 진행되는 작업의 총 시간에는 제한이 없습니다. 작업당 최대 10만 항목, 경로 깊이 64단계, 해제 프로세스 메모리 1 GiB입니다. 큰 사전이 필요한 압축, 일부 레거시 인코딩, 분할 RAR과 분할 ZIP은 지원하지 않습니다.
- 원본과 출력 위치는 본인이 관리하는 로컬 디렉터리를 사용하세요. 압축 도중 원본을 수정하지 마세요. 격리는 압축 해제기에서 문제가 생겼을 때 피해를 줄이는 조치입니다. 파일 자체의 무해성을 검사하지 않습니다. 신뢰할 수 없는 실행 파일이나 문서를 열 때는 주의하세요.

## 빌드와 테스트

Rust 1.95 이상을 사용합니다. Windows 교차 빌드는 x86_64-pc-windows-gnu 타깃과 MinGW-w64가 필요합니다. 배포 파일 생성에는 dpkg-deb와 amd64 유니코드 타깃을 지원하는 NSIS 3.10 이상이 필요합니다. UI 스크립트는 빌드 시 실행 파일에 포함됩니다.

```sh
cargo build --release --locked
cargo test --release --locked
python3 tests/archives.py
xvfb-run -a /usr/bin/python3 tests/gtk_smoke.py
/usr/bin/python3 tests/menu_smoke.py Nautilus
/usr/bin/python3 tests/menu_smoke.py Nemo
cargo build --release --locked --target x86_64-pc-windows-gnu
python3 package.py
```

선택적으로 36 GiB 이상 여유 공간이 있을 때 `python3 tests/large_zip.py`로 33 GiB ZIP64 파일의 압축과 해제를 검증할 수 있습니다. 테스트용 임시 파일은 자동으로 정리됩니다.

메뉴 테스트는 해당 GI 바인딩을 설치한 환경에서 실행합니다. Windows에서는 설치 후 PowerShell에서 아래 명령으로 실제 AppContainer를 포함한 압축·해제 테스트를 할 수 있습니다.

```powershell
$env:SECURE_ZIP_BIN = "$env:LOCALAPPDATA\Programs\SecureZip\secure-zip.exe"
py -3 tests/archives.py
```

Linux 터미널에서도 `secure-zip pack 폴더 7z --split-mib 100` 또는 `secure-zip extract 자료.7z.001`을 사용할 수 있습니다. 암호가 필요하면 `--password-stdin`을 붙여 UTF-8로 한 줄을 전달합니다. 명령행에 암호를 직접 쓰지 마세요.
