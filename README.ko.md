# OpenDeck

[English](README.md) | **한국어**

> [AgentDeck](https://github.com/blackjune67/agentdeck)에서 영감을 받았어요. OpenDeck은 AgentDeck을 Rust로 옮기는 데서 시작했어요.

OpenDeck은 Ulanzi **D200**, **D200X** 스트림 덱을 Mac용 상태판이자 실행기로 바꿔 줘요. 덱의 키에 AI 코딩 도구 사용량, 머신 상태, 주식, 시계를 보여 줘요. 키 배치, 프로필, 설정은 로컬 웹 대시보드에서 정해요.

- **AI 사용량 한눈에 보기**: Claude Code, Codex, Agy의 5시간·주간 남은 사용량과 주간 속도를 보여 줘요.
- **머신**: 이 Mac과 SSH 호스트의 CPU, 메모리, 디스크, 외장 드라이브를 보여 주고, Mole 정리를 실행해요.
- **주식**: 네이버 데이터로 국내 증시 히트맵과 포트폴리오를 보여 줘요.
- **실행기**: 홈 페이지에 Mac 앱, 기본 동작, 폴더(여러 단계 가능)를 놓아요. 프로필은 5개까지 둘 수 있어요.
- **D200X 컨트롤**: 물리 버튼 2개와 노브 3개에 동작을 지정해요. D200은 키만 있어서 대시보드에도 키만 보여요.
- **와이드 시계 키**: 움직이는 시계 디자인을 프로필마다 골라요.
- **웹 대시보드**: `http://127.0.0.1:8765`에서 덱 실시간 화면, 프로필 편집, 설정을 다뤄요. 자동·다크·라이트 테마와 한국어·영어를 지원해요.

## 준비물

- Apple Silicon Mac
- USB로 연결한 Ulanzi D200 또는 D200X. 기기가 없어도 대시보드는 쓸 수 있어요.
- 빌드용 [Rust](https://rustup.rs)(stable). Node.js는 대시보드 소스를 고칠 때만 필요해요.

## 빠른 시작

```sh
git clone https://github.com/blackjune67/OpenDeck.git
cd OpenDeck
cp config.example.json config.json
cargo build --locked --release
./target/release/opendeck
```

그다음 [http://127.0.0.1:8765](http://127.0.0.1:8765)를 열어요.

- **Ulanzi Studio를 먼저 꺼 주세요.** 덱은 한 번에 앱 하나만 쓸 수 있어요. 파일 잠금이 있어서 OpenDeck을 두 개 띄워도 같은 기기에 동시에 쓰지 않아요.
- OpenDeck은 지금 폴더의 `config.json`을 읽어요. 다른 파일을 쓰려면 `--config 경로`를 붙여요. 대시보드에서 저장한 변경은 그 파일에 기록돼요.
- `--target aarch64-apple-darwin`을 붙여 빌드했다면 실행 파일은 `target/aarch64-apple-darwin/release/opendeck`에 생겨요. 방금 빌드한 경로의 파일을 실행해 주세요.

### 권한

밝기·음량 키는 **손쉬운 사용** 권한이 있으면 가장 잘 동작하고, macOS 화면 표시도 함께 떠요. 터미널에서 OpenDeck을 실행한다면 **시스템 설정 → 개인정보 보호 및 보안 → 손쉬운 사용**에서 그 터미널을 허용하고 OpenDeck을 다시 시작해 주세요. 권한이 없어도 밝기와 음량은 바뀌지만 화면 표시는 뜨지 않아요.

## 덱 사용하기

| 페이지 | 보여 주는 것 |
| --- | --- |
| 홈 | 바로 가기, 앱, 폴더(1–10번 칸)와 프로필 키(11–14번) |
| 요약 | Claude Code, Codex, Agy 사용량과 주간 속도 비교 |
| 한도 | 서비스 하나의 5시간·주간 잔여량과 초기화 시각 |
| 머신 | 이 Mac과 SSH 머신, 외장 드라이브, Mole 상태 |
| 주식 | 증시 히트맵과 포트폴리오 |
| 기기 상세 | 머신 하나의 CPU, 메모리, 디스크, Mole 정리 |

- 요약·한도·머신·기기 상세·주식에서는 14개 화면 키가 각 기능의 전용 동작을 사용해요. **프로필 및 입력 → 홈 화면 편집**을 누르면 기기 화면을 그대로 두고 홈 키를 바꿀 수 있어요. D200X의 물리 버튼과 노브는 모든 화면에서 프로필 설정을 따라요.
- 홈의 모든 페이지와 폴더에서 1–10번 칸에 음량·밝기·페이지 이동 같은 동작을 둘 수 있어요. 이전 버전 OpenDeck의 설정은 그대로 동작하고, **프로필 및 입력**에서 미리 본 뒤 한 번만 키 동작을 홈 배치로 옮길 수 있어요. 옮기기 전에 설정 파일을 그 옆의 `.backups` 폴더에 복사해 둬요.

  > **옮긴 뒤에는 같은 설정으로 이전 버전 OpenDeck을 실행하지 마세요.** 이전 버전은 새 배치를 몰라서, 홈 칸으로 옮긴 동작이 동작하지 않거나 제대로 보이지 않아요. 이전 버전으로 돌아가려면 OpenDeck을 끄고, 백업 파일(`<설정 파일>.backups/<이름>-before-layout-format-2-<시각>.json`, 예: `config.json.backups/config-before-layout-format-2-20261218-030120.358775.json`)을 설정 파일 위에 복사한 뒤 이전 버전을 실행하세요. 이전 버전이 키 1–10을 다시 저장했더라도 사라지지 않아요. 기기는 그 값을 쓰지 않고, **프로필 및 입력**에서 새 백업과 함께 다시 옮길 수 있어요.
- 기본적으로 요약·머신·주식에서는 이전·다음 키로 화면이 바뀌지 않아요. 홈을 거치지 않고 세 화면을 오가려면 **설정 → 기기 → 이전·다음으로 기능 화면 전환**을 켜고 저장하세요. 홈과 폴더의 페이지 이동은 그대로예요.
- 가운데 키를 길게 누르면 밝기가 20, 50, 80, 100 순서로 바뀌어요.
- 주식에서 와이드 키를 짧게 누르면 가운데 **보기** 키처럼 다음 보기로 넘어가요.
- 와이드 키(14번)에 시계나 주식 지수가 보일 때 0.8초 이상 눌렀다 떼면 한 단계 위로 올라가요.

## 웹 대시보드

| 화면 | 하는 일 |
| --- | --- |
| 상태 | 덱이 연결돼 있는지, 지금 무엇을 보여 주는지 확인해요. D200X에서는 버튼과 노브가 지정된 동작과 함께 보여요. |
| 프로필 및 입력 | 홈 페이지의 앱·폴더를 배치하고, 프로필마다 키·버튼·노브 동작을 정해요. **빠른 설정**으로 준비된 묶음을 넣을 수 있어요. 삭제한 프로필은 휴지통으로 가요. |
| 설정 | 기기, 대시보드, 머신, 주식, 연동 서비스 |

대시보드 서버는 `127.0.0.1`에서만 열려요. 끄려면 `dashboard_web.enabled`를 `false`로, 포트를 바꾸려면 `dashboard_web.port`를 바꿔요. 두 값은 시작할 때 읽어요.

### 연동 서비스

**설정 → 연동 서비스**에서 해요.

- **Claude Code**: **연동하기**를 한 번 눌러요. OpenDeck이 Claude Code 상태줄에 자신을 추가하고, 원래 쓰던 상태줄 명령은 그대로 이어서 실행해요. 다음 Claude Code 응답부터 사용량이 보여요. 지우기 전에는 **연동 해제**를 눌러 원래 설정으로 되돌려 주세요.
- **Codex**: 기본으로 켜져 있어요. 이 Mac에 이미 로그인된 Codex 계정을 써요.
- **Agy**: 터미널에서 `agy`로 로그인한 뒤 **연동하기**를 눌러요. 이 Mac에서 쓰려면 SSH 호스트를 비워 두고, 원격에 설치된 Agy를 읽으려면 호스트를 입력해요.

## 개발

```sh
# dashboard_ui/를 고친 뒤 대시보드 다시 빌드 (결과는 dashboard_dist/)
cd dashboard_ui && npm ci && npm run build && cd ..

# 실행 파일 다시 빌드 (dashboard_dist/가 실행 파일 안에 들어가요)
cargo build --locked --release

# 테스트
cargo test --locked
(cd dashboard_ui && npm test)
```

- 실행 파일이 `dashboard_dist/`를 품고 있어서, 대시보드를 쓰는 데 Node나 Python이 필요 없어요. 번들 이름 `assets/index.js`, `assets/index.css`는 바꾸지 마세요.
- `./target/release/opendeck --snapshot 페이지`를 쓰면 기기 없이 페이지 내용을 JSON으로 볼 수 있어요. 예: `--snapshot 6 --view macro`

## 라이선스

MIT. D200 통신 구현은 [redphx/strmdck](https://github.com/redphx/strmdck)과 [jcalado/companion-surface-d200](https://github.com/jcalado/companion-surface-d200)을 바탕으로 했어요. 자세한 내용은 [NOTICE](NOTICE)를 봐 주세요.
