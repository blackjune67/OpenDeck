<h1 align="center">OpenDeck</h1>

<p align="center"><strong>Ulanzi D200·D200X를 Mac용 앱 실행기와 상태판으로 바꾸는 오픈소스 앱</strong><br/>Rust로 만든 앱 하나가 덱을 직접 제어하고, 내장 대시보드에서 키 배치와 설정을 관리해요.</p>

<div align="center">
    <a href="https://github.com/blackjune67/OpenDeck/actions/workflows/ci.yml">
    <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/blackjune67/OpenDeck/ci.yml?branch=develop&style=flat&label=CI"></a>
    <a href="#라이선스">
    <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue?style=flat"></a>
    <img alt="macOS 26 | 27" src="https://img.shields.io/badge/macOS-26%20%7C%2027-black?style=flat&logo=apple">
    <img alt="Apple Silicon" src="https://img.shields.io/badge/Apple%20Silicon-arm64-555?style=flat">
    <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-orange?style=flat&logo=rust">
</div>

<p align="center"><b>한국어</b> | <a href="README.en.md">English</a></p>

> [!NOTE]
> OpenDeck은 [@jakeparkcolde](https://github.com/jakeparkcolde)님의 [AgentDeck](https://github.com/jakeparkcolde/agentdeck)을 Rust로 옮기는 작업에서 출발했어요. 좋은 출발점을 만들어 주셔서 진심으로 감사드립니다.

---

## 기능

- **앱 실행기** — 자주 쓰는 앱과 폴더를 키에 배치하고, 프로필을 최대 5개까지 만들어 바꿔 쓸 수 있어요.
- **AI 사용량** — Claude Code, Codex, Agy의 5시간·주간 잔여량과 리셋 시각을 덱에서 바로 확인해요.
- **머신 상태** — 이 Mac과 SSH 호스트의 CPU, 메모리, 디스크, 외장 드라이브를 보여 줘요.
- **국내 증시** — 네이버 데이터로 히트맵, 포트폴리오, 지표를 보여 줘요.
- **시계** — 와이드 키에 여섯 가지 디자인의 시계를 띄울 수 있어요.
- **D200X 확장 입력** — 물리 버튼 2개와 노브 3개에 누르기·회전 동작을 지정할 수 있어요.
- **로컬 대시보드** — 덱을 연결하기 전에도 키를 배치할 수 있어요. 한국어·영어와 다크·라이트 모드를 지원해요.

## 지원 환경

| 항목 | 지원 |
| --- | --- |
| 기기 | Ulanzi **D200**, **D200X** |
| Mac | **Apple Silicon** |
| macOS | **26, 27** |

> [!IMPORTANT]
> 덱은 한 번에 한 앱만 제어할 수 있어요. OpenDeck을 설치하거나 실행하기 전에 **Ulanzi Studio를 종료**하세요.

## 설치

Ulanzi Studio와 실행 중인 OpenDeck을 종료한 뒤 두 방법 중 하나를 고르세요. 두 방법 모두 같은 DMG를 사용하며, 현재 커뮤니티 배포본은 Apple 공증을 받지 않았어요.

### DMG

1. [GitHub Releases](https://github.com/blackjune67/OpenDeck/releases)에서 같은 버전의 DMG와 `SHA256SUMS`를 받으세요.
2. 두 파일을 받은 폴더에서 체크섬을 확인하세요.

   ```sh
   grep 'arm64[.]dmg$' SHA256SUMS | shasum -a 256 -c -
   ```

3. DMG를 열고 **OpenDeck**을 **응용 프로그램(Applications)** 폴더로 드래그한 뒤 디스크 이미지를 추출하세요.

### Homebrew

첫 공개 릴리스 후 사용할 수 있어요. [전용 tap](https://github.com/blackjune67/homebrew-tap)을 등록하고 내용을 확인한 뒤 OpenDeck Cask만 신뢰하세요.

```sh
brew tap blackjune67/tap
brew trust --cask blackjune67/tap/opendeck
brew install --cask opendeck
```

이미 DMG로 설치했다면 앱을 종료하고 기존 앱을 응용 프로그램 폴더 밖으로 옮긴 뒤 진행하세요. 설정 폴더는 그대로 두세요.

## 처음 실행하기

1. 응용 프로그램에서 **OpenDeck**을 여세요. 개발자를 확인할 수 없다는 이유로 열리지 않으면 출처를 신뢰하는 경우에만 **시스템 설정 → 개인정보 보호 및 보안 → 보안 → 그래도 열기**를 선택하세요. 악성 소프트웨어나 파일 손상 경고가 나오면 진행하지 마세요. ([Apple의 앱 열기 안내](https://support.apple.com/ko-kr/102445))
2. 처음 실행하면 음량·화면 밝기 조절에 쓰는 **선택 권한**을 안내해요. **권한 요청**을 누르면 macOS에 요청하고, **나중에**를 누르면 바로 시작해요. 이후에는 **설정 → 기기 → macOS 제어 권한**에서 확인하세요. 권한이 없어도 지원되는 기기는 macOS 기본 표시 없이 직접 조절되고, 덱 자체 밝기에는 이 권한이 필요 없어요.
3. D200 또는 D200X를 USB로 연결하고 **상태** 화면에서 연결을 확인하세요. 오른쪽 위 **기기 선택**에서 모델을 고르면 바로 저장돼요.
4. **프로필 및 입력**에서 홈 화면의 빈칸을 고르고 **설치된 앱 선택** → **저장 및 적용**을 누르면 첫 앱 키가 만들어져요. 기본 프로필은 1~3번이 요약·머신·주식이고 4번부터 비어 있어요.

설정 창을 닫아도 덱은 계속 작동해요. 메뉴 막대의 격자 아이콘에서 **설정…**으로 다시 열고, 완전히 끄려면 **OpenDeck 종료**를 선택하세요.

### 대시보드와 설정 파일

| 항목 | 위치 |
| --- | --- |
| 대시보드 | [http://127.0.0.1:8765](http://127.0.0.1:8765) (이 Mac에서만 열려요) |
| 설정 파일 | `~/Library/Application Support/OpenDeck/config.json` |
| 설정 파일과 로그 열기 | 메뉴 막대 → **설정 파일 및 로그 보기** |

포트는 `dashboard_web.port`, 대시보드 사용 여부는 `dashboard_web.enabled`로 바꿀 수 있으며 OpenDeck을 다시 시작하면 적용돼요. 설정 창도 이 로컬 서버를 사용하므로 설정 창을 쓰려면 대시보드를 켜 두세요.

## 사용법

| 화면 | 할 수 있는 일 |
| --- | --- |
| 홈 | 1~10번 키로 앱, 폴더, 기능 화면을 열어요. 11~14번은 프로필에 지정한 동작이나 페이지 기본 동작을 사용해요. |
| 요약 → 한도 | AI 서비스별 잔여량과 리셋 시각을 확인해요. |
| 머신 → 기기 상세 | 이 Mac과 SSH 호스트의 상태를 보고, 머신을 선택해 상세 정보와 Mole 정리 기능을 사용해요. |
| 주식 | 14번을 누르면 켜 둔 보기를 설정한 순서대로 넘겨요. 보기는 **설정 → 증시**에서 고르고 정렬해요. |

- **페이지 이동** — 11·13번으로 요약 ↔ 머신 ↔ 주식을 오가고, 12번을 짧게 누르면 홈으로 돌아가요.
- **폴더에서 나가기** — 시계가 보이는 와이드 키(14번)를 0.8초 이상 눌렀다 떼면 한 단계 위로 이동해요.
- **덱 밝기** — 머신·주식 화면의 12번 홈 키를 길게 누를 때마다 20 → 50 → 80 → 100 순서로 바뀌어요.

AI 사용량은 **설정 → 연동 서비스 → 사용량**에서 서비스를 켜고 **연동하기**를 눌러 연결해요. Claude Code 사용량은 이 Mac의 터미널에서 Claude Code를 쓸 때 갱신되고, 웹이나 데스크톱 앱만 쓰면 갱신되지 않아요.

## 업데이트

- **앱에서** — 메뉴 막대의 **업데이트 확인…**을 선택하세요. **설정 → 일반 → 앱 업데이트**에서 **업데이트 자동 확인**을 켜면 하루에 한 번 확인하고, **자동 다운로드 및 설치**까지 켜면 서명을 확인한 업데이트를 앱 종료 시 설치해요.
- **Homebrew** — OpenDeck을 종료한 뒤 실행하세요. Homebrew가 DMG의 SHA-256을 자동으로 확인해요.

  ```sh
  brew update
  brew upgrade --cask opendeck
  ```

- **DMG로 직접 교체** — 메뉴 막대에서 **OpenDeck 종료**를 선택한 뒤 새 DMG의 앱으로 교체하세요.

업데이트 메뉴가 없는 이전 버전이라면 새 버전을 한 번 직접 설치하세요. 첫 공개 릴리스 전에는 업데이트 목록이 없어 확인에 실패할 수 있어요.

## 문제 해결

- **덱이 연결 끊김으로 표시돼요** — Ulanzi Studio가 실행 중이면 종료하세요. OpenDeck을 두 번 실행해도 파일 잠금 때문에 한쪽만 덱을 제어해요.
- **로그에 `warning: slow HID`가 보여요** — 덱으로 데이터를 보내는 데 시간이 오래 걸린다는 뜻이에요. OpenDeck이 시계 애니메이션을 자동으로 줄여요. 경고가 계속되면 USB 허브를 거치지 않고 Mac에 직접 연결해 보세요.
- **사용량에 정보 없음이 표시돼요** — 아직 값을 받지 못한 경우에도 이렇게 표시돼요. 이 Mac에서 해당 서비스를 한 번 사용한 뒤 서비스 옆의 안내 문구를 확인하세요.
- **OpenDeck을 삭제하려고 해요** — Claude Code를 연동했다면 먼저 Claude Code 스위치를 끄고 **연동 해제**를 눌러 기존 상태줄 명령을 복원하세요. Homebrew로 설치했다면 `brew uninstall --cask opendeck`으로 삭제해요. 개인 설정은 남아 있어요.

<details>
<summary>소스에서 실행하던 설정을 설치 앱으로 옮기기</summary>

설치 앱은 기본 설정으로 시작하며 터미널에서 쓰던 설정을 자동으로 가져오지 않아요. 기존 배치를 쓰려면 두 버전을 모두 종료하고 앱 설정 파일을 백업한 뒤, 기존 설정 파일을 `~/Library/Application Support/OpenDeck/`에 `config.json`으로 복사하세요. Claude Code를 연동했다면 기존 대시보드에서 연동을 해제한 뒤 설치 앱에서 다시 연동하세요.

이전 버전의 설정은 그대로 동작하고, **프로필 및 입력**에서 미리 본 뒤 키 동작을 새 홈 배치로 한 번 옮길 수 있어요. 옮기기 전에 설정 파일을 옆의 `.backups` 폴더에 복사해 둬요. 옮긴 뒤에는 같은 설정으로 이전 버전을 실행하지 마세요. 되돌리려면 OpenDeck을 끄고 백업 파일(`<설정 파일>.backups/<이름>-before-layout-format-2-<시각>.json`)을 설정 파일 위에 복사한 뒤 이전 버전을 실행하세요.

</details>

## 개발에 참여하기

소스에서 실행하기, 대시보드 빌드, 테스트, DMG 빌드 방법은 [CONTRIBUTING.md](CONTRIBUTING.md)에 있어요. PR은 `develop` 브랜치로 보내 주세요.

- [아키텍처 규칙](docs/public/architecture.md)
- [버전 및 배포 규칙](docs/public/versioning.md)

## 라이선스

OpenDeck은 [MIT License](LICENSE)로 배포해요. 서드파티 고지 전문은 [NOTICE](NOTICE)에 있어요.

- D200 통신 구현은 [redphx/strmdck](https://github.com/redphx/strmdck)(MIT)과 [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200)의 프로토콜 정리를 바탕으로 했어요.
- 덱 키 글꼴은 [Pretendard](https://github.com/orioncactus/pretendard) SemiBold(SIL Open Font License 1.1)를 사용해요.

## 감사의 말

- [@jakeparkcolde](https://github.com/jakeparkcolde)님의 [AgentDeck](https://github.com/jakeparkcolde/agentdeck) — OpenDeck이 출발한 프로젝트예요.
- [redphx/strmdck](https://github.com/redphx/strmdck), [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200) — D200 통신 방식을 먼저 정리해 주셨어요.
