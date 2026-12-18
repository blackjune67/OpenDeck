<h1 align="center">OpenDeck</h1>

<p align="center"><strong>Ulanzi D200과 D200X로 Mac 앱을 실행하고 AI 사용량, 시스템 상태, 국내 증시를 확인하세요.</strong></p>

<p align="center">
  <a href="https://github.com/blackjune67/OpenDeck/releases/latest"><img alt="최신 릴리스" src="https://img.shields.io/github/v/release/blackjune67/OpenDeck?label=release"></a>
  <a href="https://github.com/blackjune67/OpenDeck/actions/workflows/ci.yml"><img alt="main 브랜치 CI" src="https://img.shields.io/github/actions/workflow/status/blackjune67/OpenDeck/ci.yml?branch=main&amp;label=CI"></a>
  <img alt="macOS 26 또는 27" src="https://img.shields.io/badge/macOS-26%20%7C%2027-black?logo=apple">
  <img alt="Apple Silicon" src="https://img.shields.io/badge/Apple%20Silicon-arm64-555">
  <a href="#라이선스"><img alt="MIT 라이선스" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<p align="center">
  <b>한국어</b> · <a href="README.en.md">English</a>
</p>

OpenDeck은 [@jakeparkcolde](https://github.com/jakeparkcolde)님의 [AgentDeck](https://github.com/jakeparkcolde/agentdeck)을 Rust로 옮기는 작업에서 출발했습니다. 원작을 오픈소스로 공개해 주셔서 감사합니다.

덱이 없어도 시작할 수 있습니다. Mac에서 OpenDeck을 열고 앱을 키에 배치하거나 AI 서비스의 잔여 사용량을 확인해 보세요.

[설치](#설치) · [업데이트](#업데이트) · [빠른 시작](#빠른-시작) · [홈과 폴더 편집](#홈과-폴더-편집) · [덱 조작](#덱-조작) · [도움말](#도움말)

![앱과 폴더, 와이드 키의 플립 시계, 물리 버튼과 노브를 설정한 D200X 대시보드](docs/public/images/dashboard-ko.jpg)

## 설치

Apple Silicon Mac에서 macOS 26 또는 27이 필요합니다. 지원 기기는 Ulanzi D200과 D200X입니다. Homebrew와 DMG 중 한 가지 방법을 선택하세요.

> [!IMPORTANT]
> 두 설치 방식 모두 Apple 공증을 받지 않은 커뮤니티 빌드입니다. macOS가 개발자를 확인할 수 없다고 안내하면 출처를 신뢰하는 경우에만 **시스템 설정 → 개인정보 보호 및 보안 → 보안 → 그래도 열기**를 선택하세요. 악성 소프트웨어나 파일 손상 경고가 표시되면 설치를 중단하세요. [Apple 안내](https://support.apple.com/ko-kr/102445)

### Homebrew

```sh
brew install --cask blackjune67/tap/opendeck
```

### DMG

1. [최신 릴리스](https://github.com/blackjune67/OpenDeck/releases/latest)의 **Assets**에서 `OpenDeck-…-arm64.dmg`와 `SHA256SUMS`를 같은 폴더에 받으세요.
2. 터미널에서 해당 폴더로 이동해 아래 명령을 실행하세요. DMG 파일명 옆에 `OK`가 표시되는지 확인하세요.

   ```sh
   grep 'arm64[.]dmg$' SHA256SUMS | shasum -a 256 -c -
   ```

3. DMG를 열고 **OpenDeck**을 **응용 프로그램** 폴더로 드래그한 뒤 디스크 이미지를 꺼내세요.

## 업데이트

DMG와 Homebrew로 설치한 앱 모두 메뉴 막대에서 **OpenDeck → 업데이트 확인…**을 선택하세요. 최신 버전에서 달라진 점은 [릴리스 노트](https://github.com/blackjune67/OpenDeck/releases/latest)에서 확인할 수 있습니다.

**설정 → 일반 → 앱 업데이트**에서 **업데이트 자동 확인**을 켜면 하루에 한 번 새 버전을 확인합니다. **자동 다운로드 및 설치**까지 켜면 앱을 종료할 때 업데이트를 적용합니다.

<details>
<summary>Homebrew 명령으로 업데이트하기</summary>

OpenDeck을 종료한 뒤 실행하세요.

```sh
brew update
brew upgrade --cask --greedy-auto-updates opendeck
```

</details>

## 빠른 시작

응용 프로그램에서 **OpenDeck**을 열면 설정 창이 나타납니다. 창을 닫아도 앱은 계속 실행됩니다. 다시 열려면 메뉴 막대에서 **OpenDeck → 설정…**을 선택하세요.

처음 실행할 때 음량과 화면 밝기 조절에 macOS 기본 표시를 사용하려면 **권한 요청**을 누르세요. **나중에**를 선택해도 키를 설정하고 덱을 사용할 수 있습니다.

### 첫 앱 키 만들기

1. **프로필 및 입력**에서 홈의 빈칸을 선택하세요. 처음 설치하면 기본 프로필의 1~3번에 요약, 머신, 주식이 있습니다. 여기서는 **4번**을 예로 듭니다.
2. **설치된 앱 선택**을 누르고 메모(Notes)처럼 자주 쓰는 앱을 고르세요.
3. 선택한 칸에 앱 아이콘이 보이면 화면 아래 **저장 및 적용**을 누르세요.

<details>
<summary>D200의 4번 키에 메모 앱을 지정한 화면 보기</summary>

![4번 칸에 Notes를 선택하고 하단에 저장 및 적용 버튼이 나타난 화면](docs/public/images/first-key-ko.jpg)

</details>

### AI 사용량 확인하기

**설정 → 연동 서비스 → 사용량**에서 사용하는 서비스의 스위치를 켜고 **연동하기**를 누르세요. 연동은 확인 즉시 적용됩니다. 서비스에서 첫 응답을 받으면 같은 화면에 **5시간 잔여량**, **주간 잔여량**, **마지막 갱신**이 표시됩니다.

| 서비스 | 첫 사용량을 확인하려면 |
| --- | --- |
| Claude Code | 이 Mac의 터미널에서 Claude Code를 실행하고 대화를 시작하세요. 웹이나 데스크톱 앱만 사용하면 상태줄이 갱신되지 않습니다. |
| Codex | 이 Mac에서 Codex에 로그인하고 한 번 사용하세요. 실시간 조회가 어려우면 최근 세션 기록을 표시합니다. |
| Agy | `agy`에 로그인한 뒤 `agy usage --json`에 한도 정보가 있는지 확인하세요. 이 Mac을 사용하면 호스트는 비워 두세요. |

## 홈과 폴더 편집

**프로필 및 입력**에서 작업별로 프로필을 최대 5개까지 만들 수 있습니다. 기기가 요약, 머신, 주식 화면에 있다면 **홈 화면 편집**을 눌러 기기 화면을 유지한 채 배치를 바꿔 보세요.

| 하고 싶은 일 | 방법 |
| --- | --- |
| 기능이나 폴더 추가 | **빠른 설정**에서 요약, 주식, 머신 같은 기능이나 개발, 미디어, 새 폴더를 고르세요. 표시된 위치를 확인하고 추가 버튼을 누르세요. |
| 폴더 열기와 편집 | 폴더를 더블 클릭하면 안으로 들어갑니다. 한 번 클릭하면 이름, 모양, 버튼 동작을 바꾸거나 폴더를 옮기고 복제할 수 있습니다. |
| 페이지 추가 | 홈이나 폴더의 페이지 번호 옆에서 `+`를 누르세요. |
| 페이지 삭제 | 지울 페이지 번호를 선택하고 `−`를 누르세요. 빈 페이지는 바로 사라집니다. 내용이 있는 페이지는 삭제 범위를 먼저 보여 드립니다. 홈과 각 폴더에는 한 페이지 이상 남겨야 합니다. |
| 시계와 GIF 변경 | 14번 와이드 키를 **페이지 기본 동작**으로 두고 **시계 디자인**에서 시계 6종 중 하나를 고르거나 GIF를 올리세요. |

> [!WARNING]
> 페이지를 잘못 지웠다면 삭제 직후 알림에서 **실행 취소**를 누르세요. **저장 및 적용** 후에는 삭제한 페이지와 그 안의 항목을 폴더 휴지통에서 복원할 수 없습니다.

## 덱 조작

Ulanzi Studio를 종료하고 덱을 USB로 연결하세요. 대시보드 오른쪽 위 **기기 선택**에서 실제 모델을 고르고 **상태**에서 연결을 확인하세요. 앞에서 4번 키에 메모 앱을 저장했다면 홈에서 4번을 눌러 보세요.

### 홈과 폴더

- **1~10번**은 현재 페이지에만 적용됩니다. **11~14번**은 같은 프로필의 홈과 모든 폴더에서 공통으로 사용합니다.
- 각 화면 키에 **짧게 누르기**와 **길게 누르기**를 따로 지정할 수 있습니다. 예를 들어 짧게 누르면 재생/일시정지, 0.8초 이상 눌렀다 떼면 음소거가 되도록 설정해 보세요.
- **D200X**는 물리 버튼 2개와 노브 3개도 설정할 수 있습니다.

### 요약, 머신, 주식

홈에서 지정한 동작은 기능 화면과 상세 화면에 영향을 주지 않습니다. 요약, 머신, 주식 화면에서는 **11번**과 **13번**으로 앞뒤 화면을 오가고 **12번**으로 홈에 돌아갑니다.

| 화면 | 주요 조작 |
| --- | --- |
| 요약 | 서비스를 누르면 한도와 리셋 시각이 나타납니다. 상세 화면에서 14번을 누르면 요약으로 돌아옵니다. 요약에서 14번을 누르면 시계와 추천 서비스, 다음 리셋, 갱신 시각이 번갈아 나타납니다. |
| 머신 | 이 Mac이나 SSH로 연결한 Mac을 선택해 CPU, 메모리, 디스크 상태를 확인합니다. |
| 주식 | **설정 → 증시**에서 원하는 보기와 순서를 정하세요. 14번을 누를 때마다 다음 보기로 넘어갑니다. |

머신이나 주식 화면에서 12번을 길게 누르면 덱 밝기가 20, 50, 80, 100 순서로 바뀝니다.

<details>
<summary>다른 Mac을 SSH로 연결하기 (Tailscale 예시)</summary>

두 Mac에서 같은 Tailscale 계정으로 로그인하고, 연결할 Mac의 [Tailscale](https://tailscale.com) 주소(`100.x.y.z`)를 확인하세요.

1. **연결할 Mac**에서 **시스템 설정 → 일반 → 공유 → 원격 로그인**을 켜세요.
2. OpenDeck의 **설정 → 머신**에서 머신을 추가하고 **SSH**에 `사용자@100.x.y.z`를 입력한 뒤 **연결 확인**을 누르세요.
3. **처음 보는 호스트**가 나오면 상대 Mac의 터미널에서 `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`을 실행하세요. 지문이 일치할 때만 **이 Mac을 신뢰**를 누르세요.
4. **키 등록 필요**가 나오면 **키 등록**을 누르고 상대 Mac 계정의 비밀번호를 한 번 입력하세요. OpenDeck은 전용 키(`~/.ssh/opendeck_ed25519`)를 만들어 등록합니다. 비밀번호는 저장하지 않고, 기존 SSH 키도 그대로 둡니다.

| 표시 | 확인할 것 |
| --- | --- |
| 원격 로그인 꺼짐 | 상대 Mac에서 원격 로그인과 허용 사용자 목록을 확인하세요. |
| 응답 없음 | 상대 Mac이 잠자기 중인지, Tailscale 연결이 끊겼는지 확인하세요. |
| 호스트 키 바뀜 | 상대 Mac이 맞는지 확인하세요. OpenDeck은 바뀐 키를 자동으로 받아들이지 않습니다. |
| 비밀번호 로그인 막힘 | 화면에 나온 공개 키를 상대 Mac의 `~/.ssh/authorized_keys`에 직접 추가하세요. |

등록을 취소하려면 상대 Mac의 `~/.ssh/authorized_keys`에서 등록한 OpenDeck 공개 키에 해당하는 줄만 지우세요.

</details>

## 도움말

- [설정 파일 위치와 macOS 권한](docs/public/configuration.md)
- [설정 백업과 다른 Mac으로 이전하기](docs/public/migration.md)
- [기기 연결과 사용량 문제 해결, 앱 삭제](docs/public/troubleshooting.md)

## 개발에 참여하기

소스 실행, 대시보드 빌드, 테스트, DMG 제작 방법은 [기여 가이드](CONTRIBUTING.md)를 참고하세요. PR은 `develop` 브랜치로 보내 주세요.

[아키텍처 규칙](docs/public/architecture.md) · [버전 및 배포 규칙](docs/public/versioning.md)

## 라이선스

OpenDeck은 [MIT 라이선스](LICENSE)로 배포합니다. 서드파티 고지 전문은 [NOTICE](NOTICE)에 있습니다.

- D200 통신 구현은 [redphx/strmdck](https://github.com/redphx/strmdck)(MIT)과 [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200)의 프로토콜 정리를 바탕으로 구현했습니다.
- 덱 키 글꼴은 [Pretendard](https://github.com/orioncactus/pretendard) SemiBold(SIL Open Font License 1.1)를 사용합니다.
