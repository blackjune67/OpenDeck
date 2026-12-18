<h1 align="center">OpenDeck</h1>

<p align="center"><strong>Ulanzi D200·D200X를 Mac용 앱 실행기와 상태판으로 바꾸는 오픈소스 앱</strong></p>

<div align="center">
    <a href="https://github.com/blackjune67/OpenDeck/actions/workflows/ci.yml">
    <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/blackjune67/OpenDeck/ci.yml?branch=develop&style=flat&label=CI"></a>
    <a href="#라이선스">
    <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue?style=flat"></a>
    <img alt="macOS 26 | 27" src="https://img.shields.io/badge/macOS-26%20%7C%2027-black?style=flat&logo=apple">
    <img alt="Apple Silicon" src="https://img.shields.io/badge/Apple%20Silicon-arm64-555?style=flat">
</div>

<p align="center"><b>한국어</b> | <a href="README.en.md">English</a></p>

> [!NOTE]
> OpenDeck은 [@jakeparkcolde](https://github.com/jakeparkcolde)님의 [AgentDeck](https://github.com/jakeparkcolde/agentdeck)을 Rust로 옮기는 작업에서 출발했어요. 좋은 출발점을 만들어 주셔서 진심으로 감사드립니다.

덱에서 자주 쓰는 앱을 열고 AI 사용량, Mac 상태, 국내 증시를 확인하세요. 기기를 연결하기 전에도 대시보드에서 키를 배치할 수 있어요.

![D200X에 앱과 폴더를 배치하고 와이드 키의 플립 시계를 선택한 대시보드](docs/public/images/dashboard-ko.jpg)

*D200X 설정 예시 · 앱과 폴더, 물리 버튼 2개, 노브 3개에 원하는 동작을 지정했어요.*

## 설치

**Apple Silicon Mac과 macOS 26 또는 27**이 필요해요. 기기는 Ulanzi D200과 D200X를 지원해요.

Homebrew나 [최신 릴리스의 DMG](https://github.com/blackjune67/OpenDeck/releases/latest) 중 하나를 선택해 설치하세요. 기존 설정이 있다면 새 버전을 실행하기 전에 [백업과 설정 이전](docs/public/migration.md)을 확인하세요.

### Homebrew

```sh
brew install --cask blackjune67/tap/opendeck
```

### DMG

1. [GitHub Releases](https://github.com/blackjune67/OpenDeck/releases)에서 같은 버전의 DMG와 `SHA256SUMS`를 받으세요.
2. 두 파일을 받은 폴더에서 다음 명령을 실행하고 결과가 `OK`인지 확인하세요.

   ```sh
   grep 'arm64[.]dmg$' SHA256SUMS | shasum -a 256 -c -
   ```

3. DMG를 열고 **OpenDeck**을 **응용 프로그램** 폴더로 드래그한 뒤 디스크 이미지를 꺼내세요.

## 처음 실행하기

응용 프로그램에서 **OpenDeck**을 여세요. 음량과 화면 밝기를 조절할 때 macOS 기본 표시를 보려면 **권한 요청**을 누르세요. **나중에**를 선택해도 덱을 사용할 수 있어요.

> [!IMPORTANT]
> 두 설치 방식 모두 Apple 공증을 받지 않은 커뮤니티 배포본을 사용해요. macOS가 개발자를 확인할 수 없다고 할 때는 출처를 신뢰하는 경우에만 **시스템 설정 → 개인정보 보호 및 보안 → 보안 → 그래도 열기**를 선택하세요. 악성 소프트웨어나 파일 손상 경고가 나오면 중단하세요. [Apple 안내](https://support.apple.com/ko-kr/102445)

### 첫 앱 키 만들기

1. **프로필 및 입력**에서 홈의 **4번** 빈칸을 선택하세요. 처음에는 1~3번에 요약·머신·주식이 있어요.
2. **설치된 앱 선택**에서 메모(`Notes`)처럼 자주 쓰는 앱을 고르세요.
3. 4번 칸에 앱 아이콘이 보이면 화면 아래 **저장 및 적용**을 누르세요.

<details>
<summary>D200에서 4번에 메모 앱을 지정한 화면 보기</summary>

![4번 칸에 Notes를 선택하고 하단에 저장 및 적용 버튼이 나타난 화면](docs/public/images/first-key-ko.jpg)

</details>

### AI 사용량 확인하기

1. **설정 → 연동 서비스 → 사용량**에서 Claude Code, Codex, Agy 중 사용하는 서비스의 스위치를 켜고 **연동하기**를 누르세요.
2. 서비스를 한 번 사용한 뒤 같은 화면에서 5시간·주간 잔여량을 확인하세요. Claude Code는 이 Mac의 터미널에서 실행해야 상태줄을 통해 사용량이 갱신돼요.

## 덱 연결과 조작

**Ulanzi Studio를 종료**한 뒤 덱을 USB로 연결하세요. 대시보드 오른쪽 위 **기기 선택**에서 모델을 고르고 **상태**에서 연결을 확인하세요. 홈에서 4번을 누르면 방금 저장한 앱이 열려요.

**프로필 및 입력**에서 홈이나 폴더의 화면 키(1~14번)를 선택하면 **짧게 누르기**와 **길게 누르기**를 따로 지정할 수 있어요. 예를 들어 짧게 누르면 재생·일시정지, 0.8초 이상 눌렀다 떼면 음소거가 되도록 설정해 보세요. 1~10번은 현재 페이지에, 11~14번은 같은 프로필의 홈과 모든 폴더에 적용돼요. 기능 화면과 상세 화면은 기존 조작을 유지해요.

| 화면 | 조작 |
| --- | --- |
| 홈 | 1~10번으로 앱·폴더·기능을 열어요. **프로필 및 입력**에서 프로필을 최대 5개까지 만들고 14번 키의 시계 디자인을 6종 중에서 고를 수 있어요. |
| 요약 | 서비스를 누르면 한도와 리셋 시각이 보여요. 14번을 누르면 상세에서 요약으로 돌아와요. 요약에서 14번을 누르면 시계와 추천 서비스·다음 리셋·갱신 시각이 번갈아 보여요. |
| 머신 | 이 Mac이나 SSH 호스트를 선택해 CPU·메모리·디스크 상태를 확인해요. |
| 주식 | **설정 → 증시**에서 보기를 고르고 순서를 정하세요. 14번을 누를 때마다 다음 보기로 넘어가요. |

요약·머신·주식에서는 **11번**과 **13번**으로 앞뒤 화면을 오가고 **12번**으로 홈에 돌아가요. 머신·주식에서 12번을 길게 누르면 덱 밝기가 20 → 50 → 80 → 100 순으로 바뀌어요.

### 다른 Mac을 SSH로 연결하기 (Tailscale)

머신 화면에서 다른 Mac의 상태도 볼 수 있어요. 집 밖에 있는 Mac은 [Tailscale](https://tailscale.com)로 연결하면 편해요. 연결할 Mac은 **macOS**여야 해요.

1. 두 Mac 모두 Tailscale에 같은 계정으로 로그인하고, 연결할 Mac의 Tailscale 주소(`100.x.y.z`)를 확인하세요.
2. **연결할 Mac**에서 **시스템 설정 → 일반 → 공유 → 원격 로그인**을 켜세요. OpenDeck이 실행 중인 Mac이 아니라 상대 Mac에서 켜야 해요.
3. OpenDeck의 **설정 → 머신**에서 머신을 추가하고 **SSH**에 `사용자@100.x.y.z`를 적은 뒤 **연결 확인**을 누르세요.
4. 처음이면 **처음 보는 호스트**가 나와요. 상대 Mac의 터미널에서 `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`로 본 지문과 같으면 **이 Mac을 신뢰**를 누르세요.
5. **키 등록 필요**가 나오면 **키 등록**을 누르고 상대 Mac 계정의 비밀번호를 한 번 입력하세요. OpenDeck이 전용 키(`~/.ssh/opendeck_ed25519`)를 만들어 상대 Mac에 등록해요. 비밀번호는 저장하지 않고, 기존 SSH 키도 건드리지 않아요.

| 표시 | 확인할 것 |
| --- | --- |
| 원격 로그인 꺼짐 | 상대 Mac의 원격 로그인이 꺼져 있어요. 이미 켜져 있다면 껐다 다시 켜고, 허용 사용자에 계정이 있는지 보세요. |
| 응답 없음 | 상대 Mac이 잠자기 중이거나 Tailscale 연결이 끊겼어요. |
| 호스트 키 바뀜 | 같은 Mac인지 확인하세요. OpenDeck은 바뀐 키를 자동으로 받아들이지 않아요. |
| 비밀번호 로그인 막힘 | 화면에 나온 공개 키를 상대 Mac의 `~/.ssh/authorized_keys`에 직접 추가하세요. |

등록을 취소하려면 상대 Mac의 `~/.ssh/authorized_keys`에서 끝이 `opendeck`인 줄을 지우세요.

## 업데이트와 도움말

설정 창을 닫아도 덱은 계속 작동해요. 메뉴 막대의 OpenDeck 아이콘을 눌러 **설정…**을 다시 열거나 **업데이트 확인…**을 선택하세요.

**설정 → 일반 → 앱 업데이트**에서 **업데이트 자동 확인**을 켜면 매일 새 버전을 확인해요. **자동 다운로드 및 설치**까지 켜면 앱을 종료할 때 업데이트를 설치해요.

[설정 파일과 권한](docs/public/configuration.md) · [백업과 설정 이전](docs/public/migration.md) · [연결·사용량 문제와 앱 삭제](docs/public/troubleshooting.md)

## 개발에 참여하기

소스에서 실행하기, 대시보드 빌드, 테스트, DMG 빌드 방법은 [CONTRIBUTING.md](CONTRIBUTING.md)에 있어요. PR은 `develop` 브랜치로 보내 주세요.

- [아키텍처 규칙](docs/public/architecture.md)
- [버전 및 배포 규칙](docs/public/versioning.md)

## 라이선스

OpenDeck은 [MIT License](LICENSE)로 배포해요. 서드파티 고지 전문은 [NOTICE](NOTICE)에 있어요.

- D200 통신 구현은 [redphx/strmdck](https://github.com/redphx/strmdck)(MIT)과 [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200)의 프로토콜 정리를 바탕으로 했어요.
- 덱 키 글꼴은 [Pretendard](https://github.com/orioncactus/pretendard) SemiBold(SIL Open Font License 1.1)를 사용해요.
