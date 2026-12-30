#!/bin/bash
# Install or upgrade the bundled release through the system package manager.
set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
gui=false
if [[ ! -t 0 && -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v zenity >/dev/null; then
    gui=true
fi

notify() {
    printf '%s\n' "$2"
    if "$gui"; then
        zenity "--$1" --title="Secure Zip" --no-markup --width=380 --text="$2" || true
    fi
}
fail() { notify error "$1" >&2; exit 1; }

[[ -r /etc/os-release ]] || fail "사용 중인 리눅스 종류를 확인하지 못했습니다."
. /etc/os-release
case "${ID:-}" in
    ubuntu) platform=ubuntu ;;
    linuxmint) platform=mint ;;
    *) fail "Ubuntu 24.04, Ubuntu 26.04 또는 Linux Mint 22.3 Cinnamon에서 실행해 주세요." ;;
esac
[[ $(dpkg --print-architecture) == amd64 ]] || fail "이 설치 파일은 64비트 인텔 또는 AMD 컴퓨터용입니다."

dir="$root/dist"
manifest="$dir/SHA256SUMS"
missing="설치 파일을 찾을 수 없습니다. Linux 배포 파일 전체를 풀고 그 안의 install.sh를 실행해 주세요."
[[ -f "$manifest" ]] || fail "$missing"
# The release manifest lists one build per desktop, even if older files remain.
entry=$(awk -v p="$platform" '$2 ~ ("^secure-zip-" p "_[0-9.]+_amd64[.]deb$") {print $0}' "$manifest")
[[ -n "$entry" && "$entry" != *$'\n'* ]] || fail "$missing"
name=${entry##* }
package="$dir/$name"
[[ -f "$package" ]] || fail "$missing"
(cd "$dir" && printf '%s\n' "$entry" | sha256sum --check --status -) ||
    fail "설치 파일이 손상되었습니다. 배포 파일을 다시 받아 주세요."
[[ $(dpkg-deb -f "$package" Package) == secure-zip ]] || fail "Secure Zip 설치 파일이 아닙니다."
version=$(dpkg-deb -f "$package" Version)
installed=$(dpkg-query -W -f='${db:Status-Status} ${Version}' secure-zip 2>/dev/null || true)
action=설치
if [[ $installed == installed\ * ]]; then
    current=${installed#installed }
    if dpkg --compare-versions "$current" ge "$version"; then
        notify info "Secure Zip $current 버전이 이미 설치되어 있습니다. 업데이트할 필요가 없습니다."
        exit 0
    fi
    action=업데이트
fi

admin=()
if (( EUID != 0 )); then
    if "$gui" && command -v pkexec >/dev/null; then
        admin=(/usr/bin/pkexec)
    elif [[ -t 0 ]] && command -v sudo >/dev/null; then
        admin=(/usr/bin/sudo)
        if ! /usr/bin/sudo -n /usr/bin/true 2>/dev/null; then
            echo "컴퓨터 로그인 암호를 입력하고 Enter를 누르세요. 입력한 글자는 표시되지 않습니다."
            /usr/bin/sudo -v || fail "관리자 권한을 확인하지 못했습니다. 로그인 암호를 확인해 주세요."
        fi
    elif command -v pkexec >/dev/null; then
        admin=(/usr/bin/pkexec)
    else
        fail "관리자 권한이 필요합니다. 터미널에서 sudo bash install.sh를 실행해 주세요."
    fi
fi
# APT's restricted _apt account cannot read most users' home folders.
# Stage only the public package, with an unpredictable name and no directory listing.
stage=$(mktemp -d /tmp/secure-zip-install.XXXXXXXXXX) || fail "디스크 용량이 부족합니다."
trap 'rm -f -- "$stage/$name"; rmdir -- "$stage"' EXIT
install -m 0644 "$package" "$stage/$name" || fail "디스크 용량이 부족합니다."
(cd "$stage" && printf '%s\n' "$entry" | sha256sum --check --status -) ||
    fail "설치 파일이 손상되었습니다. 배포 파일을 다시 받아 주세요."
chmod 0711 "$stage"
package="$stage/$name"
echo "Secure Zip $version $action 중입니다. 잠시 기다려 주세요."
# Only elevate the system package manager. APT installs the correct Python
# extension and GTK dependencies and handles upgrades from previous releases.
if ! "${admin[@]}" /usr/bin/apt-get -y --no-remove --no-install-recommends install "$package" >/dev/null 2>&1; then
    fail "$action 작업을 마치지 못했습니다. 인터넷 연결과 관리자 암호를 확인하고 소프트웨어 관리자를 닫은 뒤 다시 시도해 주세요."
fi
[[ $(dpkg-query -W -f='${db:Status-Status} ${Version}' secure-zip 2>/dev/null) == "installed $version" ]] ||
    fail "설치된 버전을 확인하지 못했습니다. 다시 실행해 주세요."
notify info "Secure Zip $version $action 완료

로그아웃한 뒤 다시 로그인하세요.
폴더나 압축 파일을 마우스 오른쪽 버튼으로 클릭하면 새 메뉴가 보입니다."
