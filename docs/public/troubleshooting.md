# 문제 해결과 앱 삭제

[OpenDeck으로 돌아가기](../../README.md) · [English](troubleshooting.en.md)

## 덱이 연결 끊김으로 표시될 때

덱은 한 번에 한 앱만 제어할 수 있습니다. Ulanzi Studio와 중복 실행한 OpenDeck을 종료하세요. 오른쪽 위에서 실제 모델을 선택하고 USB를 다시 연결한 뒤 **상태**를 확인하세요.

## 기기 반응이 느리고 로그에 `warning: slow HID`가 보일 때

Mac에서 덱으로 데이터를 보내는 데 시간이 오래 걸리면 OpenDeck이 시계 애니메이션 속도를 자동으로 낮춥니다. 경고가 반복되면 USB 허브를 빼고 Mac에 직접 연결해 보세요. [로그 위치 확인하기](configuration.md)

## 사용량이 ‘정보 없음’으로 표시될 때

첫 응답을 받기 전에도 이렇게 표시됩니다. **설정 → 연동 서비스 → 사용량**에서 서비스 옆의 안내를 확인하세요.

- **Claude Code**: 이 Mac의 터미널에서 Claude Code를 실행하고 연동한 뒤 대화를 시작하세요. 웹이나 데스크톱 앱만 사용하면 상태줄이 갱신되지 않습니다.
- **Codex**: 이 Mac에서 Codex에 로그인하고 한 번 사용하세요. 실시간 조회가 안 되면 최근 세션 기록이 표시될 수 있습니다.
- **Agy**: 지정한 호스트에서 `agy`에 로그인하고 `agy usage --json`에 한도 정보가 있는지 확인하세요. 호스트가 비어 있으면 이 Mac을 사용합니다.

## 업데이트를 확인할 수 없을 때

첫 공개 릴리스 전에는 업데이트 목록이 없을 수 있습니다. 로컬 테스트 빌드에서는 자동 확인이 꺼져 있습니다. 공개 릴리스 이후 업데이트 메뉴가 없는 버전은 한 번 직접 업데이트하세요.

- **Homebrew**로 설치했다면 OpenDeck을 종료하고 아래 명령을 실행하세요.

  ```sh
  brew update
  brew upgrade --cask opendeck
  ```

- **DMG**로 설치했다면 OpenDeck을 종료한 뒤 [새 DMG의 체크섬을 확인](../../README.md#dmg)하고 응용 프로그램 폴더의 앱을 교체하세요.

## OpenDeck 삭제하기

1. Claude Code를 연동했다면 **설정 → 연동 서비스 → 사용량**에서 Claude Code 스위치를 끄고 **연동 해제**를 눌러 기존 상태줄 명령을 복원하세요.
2. 메뉴 막대에서 **OpenDeck 종료**를 선택하세요.
3. Homebrew로 설치했다면 `brew uninstall --cask opendeck`을 실행하세요. DMG로 설치했다면 응용 프로그램 폴더의 **OpenDeck**을 휴지통으로 옮기세요.

앱을 삭제해도 [개인 설정 파일](configuration.md)은 남아 있습니다.
