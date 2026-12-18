# OpenDeck macOS 배포 안내

대상은 Apple Silicon과 macOS 26·27이다. 모든 명령은 저장소 루트에서 실행한다.
버전은 [VERSIONING.md](VERSIONING.md)에 따라 정한다.

## 어느 작업에 인증서가 필요한가

| 작업 | 필요한 항목 |
| --- | --- |
| 개발용 DMG 빌드 (옵션 없음) | 로컬 임시 서명. 앱 업데이트는 비활성화된다. |
| 음량·밝기 키 등 제어 기능 | 각 사용자가 필요한 경우 macOS에서 [손쉬운 사용](https://support.apple.com/guide/mac-help/allow-accessibility-apps-to-access-your-mac-mh43185/mac)을 허용한다. |
| Gatekeeper가 개발자를 확인하는 공증 배포 | 배포자가 Developer ID Application으로 서명하고 Apple 공증을 받는다. [Gatekeeper 안내](https://support.apple.com/en-us/102445) |
| Sparkle 자동 업데이트 파일과 목록 검증 | 배포자는 Sparkle 개인 키로 서명하고 설치 앱은 내장 공개 키로 검증한다. |

사용자가 부여하는 기능별 권한과 개발자의 배포 서명은 독립적이다. 서명된 앱도 필요할 때 권한을 요청한다.
최초 실행 확인이나 설치 권한 요청이 나타날 수 있다. 일반 사용자는 개발자 계정이나 인증서가 필요 없다.

## 현재 배포 방식 — DMG와 Homebrew

**Apple Developer Program 가입 없이** 커뮤니티 빌드를 배포한다. Apple 공증은 없으며
DMG와 Homebrew 모두 같은 앱에 [Sparkle](https://sparkle-project.org/documentation/)을 포함한다.
앱 설치와 처음 실행하는 방법은 [한국어 안내](README.ko.md#설치하기)를 참고한다.

### 자동 업데이트와 서명

메뉴 막대에서 직접 확인할 수 있고 설정 → 일반에서 자동 확인과 자동 설치를 따로 선택한다.
[기본 주기](https://sparkle-project.org/documentation/customization/)는 24시간이다. 자동 설치를 선택하면
앱 종료 시 설치할 수 있다. 첫 공개 전에는 `releases/latest/download/appcast.xml`이 없어 확인에 실패할 수 있다.
[Homebrew Cask](https://docs.brew.sh/Cask-Cookbook)는 `auto_updates true`로 앱 자체 업데이트를 표시한다.

커뮤니티 앱과 Sparkle은 공통 Apple Team ID가 없다. [라이브러리 검증 예외](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation)를
앱 본체에만 부여하고 [라이브러리 제약](https://developer.apple.com/documentation/security/defining-launch-environment-and-library-constraints)으로
시스템 외부 라이브러리를 빌드에 포함한 arm64 Sparkle의 CDHash로 제한한다. Rust 실행 파일과 공증 빌드에는 이 예외가 없다.
Sparkle 압축 파일은 고정 SHA-256으로 검증한다. 업데이트 목록과 DMG는 Ed25519로 서명하고 앱은 내장 공개 키로 검증한다.

### 내 Mac에서만 준비하고 검증하기

저장소 루트에서 실행한다. Rust, Xcode 명령줄 도구, Homebrew가 필요하다. 업데이트 시험에는 Python 3과 macOS GUI 세션을 사용한다.
대시보드 소스를 수정했다면 먼저 `dashboard_ui`에서 `npm ci`와 `npm run build`를 실행한다.

```sh
./packaging/macos/build.sh --community
./packaging/homebrew/test-cask.sh
./packaging/macos/test-updates.sh
```

`target/community/v0.2.0/` 아래에 다음 파일이 생성된다. 버전은 Cargo.toml을 따른다.

- `OpenDeck-0.2.0-arm64.dmg`에는 임시 서명한 앱, Applications 링크, 한글·영문 설치 안내가 들어 있다.
- `SHA256SUMS`는 이 DMG의 SHA-256을 담는다.
- `Casks/opendeck.rb`는 같은 DMG의 버전별 GitHub 주소와 SHA-256을 고정한다.

테스트는 임시 Homebrew와 별도 Applications 폴더에 설치한다. 시험용 Cask에서만 주소를 로컬 DMG로 바꾼다.
설치한 앱 버전과 코드 서명을 검증하고 짧은 이름으로 업그레이드를 확인한다. 실제 사용자의 설치본을 교체하거나
macOS의 격리 속성·보안 설정을 변경하지 않는다. 공개 전에 인터넷에서 내려받은 복사본으로 보안 안내도 확인한다.

### 공개 준비

변경 사항을 커밋한 뒤 깨끗한 작업 트리에서 실행한다. GitHub CLI 로그인, 저장소 쓰기 권한과 아래 3절의 Sparkle 서명 키가 필요하다.
아래 두 명령은 공개하지 않는다.

```sh
./packaging/macos/release.sh --community check
./packaging/macos/release.sh --community prepare
```

Rust와 대시보드 테스트, 재빌드 일치 여부, 업데이트 설치, DMG 및 Cask를 검증한다.
`target/releases/community/v버전/`에 최종 DMG, 서명된 `appcast.xml`, 두 파일의 `SHA256SUMS`, Cask와 커밋 ID를 보관한다. 이미 준비한 버전은 덮어쓰지 않는다.
기존 정식 릴리스가 있으면 가장 높은 버전의 서명된 목록을 검증하고 표시 버전과 빌드 번호를 모두 비교한다.
공증 배포로 전환한 뒤에는 커뮤니티 빌드 게시를 차단한다.

### 실제 공개

원격 저장소에 준비한 커밋을 올린 뒤 공개를 결정했을 때만 실행한다. 아래 버전은 예시다.

```sh
./packaging/macos/release.sh --community publish v0.2.0
./packaging/homebrew/publish.sh v0.2.0
```

첫 명령은 OpenDeck의 GitHub Release 초안에 DMG, `appcast.xml`, `SHA256SUMS`를 올린다. 세 파일을 내려받아 준비본과 대조하고
Latest로 공개하고 고정 주소의 업데이트 목록을 대조한다. 두 번째 명령은 공개 주소에서 받은 DMG를 다시 대조하고 Cask를 게시한다.
[전용 Tap](https://github.com/blackjune67/homebrew-tap)에 미리 등록한 `Casks/opendeck.rb`는 첫 출시 전까지 `disable!`로 설치를 차단한다.
공개 DMG와 준비본이 일치하면 두 번째 명령이 실제 배포 파일의 SHA-256을 담은 Cask로 교체하면서 설치가 활성화된다.
테스트용 DMG의 체크섬을 그대로 두고 `disable!`만 수동으로 제거하지 않는다. Cask 게시에 실패하면 원인을 해결하고 두 번째 명령만 재시도한다.
태그나 공개 파일은 교체하지 않는다.

개인 계정명은 GitHub가 설치 저장소를 찾을 때 사용한다. 첫 등록 후에는 `opendeck`만 쓴다.
Homebrew 7에서는 `brew tap`만으로 신뢰가 설정되지 않아 [Cask 단위 신뢰 등록](https://docs.brew.sh/Taps)이 필요하다.
첫 공개 후 깨끗한 환경에서 다음 명령을 검증한다.

```sh
brew tap blackjune67/tap
brew trust --cask blackjune67/tap/opendeck
brew install --cask opendeck
```

수동으로 업데이트할 경우 Homebrew 사용자는 앱을 종료하고 `brew update`와 `brew upgrade --cask opendeck`을 실행한다.
DMG로 직접 설치한 사용자는 응용 프로그램의 앱을 새 버전으로 교체한다.
개인 설정 파일은 두 방식 모두 `~/Library/Application Support/OpenDeck/config.json`을 사용한다.

## 향후 선택 사항 — Developer ID와 공증을 이용하는 배포

아래 1·2절은 공증 배포용이다. 3절의 Sparkle 서명 키는 커뮤니티 배포에도 필요하다.

### 최초 한 번, 배포 담당자가 할 일

### 1. Apple 인증서 발급

1. [Apple Developer 계정](https://developer.apple.com/account/)에서 Apple Developer Program 가입 상태와 팀 ID를 확인한다.
   조직 계정은 Account Holder가 발급한다. 이미 유효한 인증서와 그 개인 키가 이 Mac에 있으면 재발급을 건너뛴다.
2. Spotlight에서 **키체인 접근**을 연다. 메뉴 막대에서 **키체인 접근 → 인증서 지원 → 인증 기관에 인증서 요청**을 선택한다.
   이메일과 이름을 입력하고 CA 이메일은 비워 둔다. 디스크에 저장을 선택해 CSR 파일을 만든다.
   [Apple CSR 생성 안내](https://developer.apple.com/help/account/certificates/create-a-certificate-signing-request/)
3. [Certificates](https://developer.apple.com/account/resources/certificates/list)에서 + 버튼을 누른다.
   Developer ID 항목에서 **Developer ID Application**을 선택한다. Installer는 PKG용이다.
   이 Mac에서 만든 CSR을 올리고 인증서를 내려받아 더블클릭한다.
   [Apple 인증서 발급 안내](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)
4. 아래 결과에 Developer ID Application이 나타나는지 확인한다. 한 개이면 배포 스크립트가 자동 선택한다.
   여러 개이면 아래 예시의 이름을 실제 인증서 전체 이름으로 바꿔 지정한다.

```sh
security find-identity -v -p codesigning
# 여러 개일 때만 실행
export DEVELOPER_ID_APPLICATION='Developer ID Application: 이름 (TEAMID)'
```

### 2. 공증 자격 증명 등록

[Apple 계정](https://account.apple.com/)의 로그인 및 보안에서 [앱 암호](https://support.apple.com/en-us/102654)를 생성한다.
아래 이메일과 팀 ID를 바꾸고 실행한다. 암호는 터미널의 보안 입력 요청이 나타날 때만 입력한다.
Apple 계정의 일반 로그인 암호, 앱 암호, 인증서 개인 키를 채팅이나 Git에 올리지 않는다.

```sh
xcrun notarytool store-credentials OpenDeck-notary \
  --apple-id '개발자계정@example.com' --team-id 'TEAMID'
```

이미 다른 이름으로 등록했다면 `export NOTARY_PROFILE='기존 프로필명'`을 사용해도 된다.
이후 [Apple 공증](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)은 준비 명령이 처리한다.

### 3. Sparkle 키 보관과 사전 검사

최초 설정한 Mac의 로그인 키체인에 `com.github.blackjune67.OpenDeck` 계정으로 만든 키를 계속 사용한다.
공개 키만 [Info.plist](packaging/macos/Info.plist)에 들어 있다. 새 Mac에서도 같은 키가 필요하다.
키체인 접근에서 **Private key for signing Sparkle updates**의 계정명을 확인하고,
암호화된 백업에 보관한다. Apple 인증서와 개인 키도 별도로 안전하게 백업한다.
백업이나 복원에 필요하면 [Sparkle 공식 키 관리 방법](https://sparkle-project.org/documentation/)을 따른다.
키가 없거나 불일치하면 배포를 중단하고 원래 키를 복원한다. 임의로 공개 키를 교체하지 않는다.

```sh
gh auth status
./packaging/macos/release.sh check
```

인증서, 공증 자격 증명, Sparkle 공개 키 일치, GitHub 저장소 쓰기 권한이 모두 통과해야 한다.
GitHub Pages나 GitHub Actions에 개인 키를 등록할 필요가 없다. 배포용 Mac에서 GitHub CLI로 실행한다.

### 공증 버전을 배포할 때

### 준비 및 확인

Rust, Node.js와 npm, Python 3, Xcode 명령줄 도구, GitHub CLI가 필요하다.
업데이트 시험에는 macOS GUI 세션을 사용한다. 설치된 앱에는 Node.js나 Python이 필요 없다.
배포할 코드를 커밋하고 작업 트리가 깨끗한지 확인한다.

```sh
./packaging/macos/release.sh prepare
```

테스트와 대시보드 재빌드 검증 후 앱, Rust 실행 파일, Sparkle 및 DMG를 서명한다.
Apple 공증 서비스로 DMG를 전송하고 티켓을 붙인다. 그 **최종 파일**과 업데이트 목록에 서명한다.
검증을 통과한 파일은 `target/releases/v버전/`에 모인다. 이 단계는 GitHub에 공개하지 않는다.
같은 버전의 준비 폴더가 이미 있으면 덮어쓰지 않는다.

### 배포 직전 시험

- `./packaging/macos/test-updates.sh`는 임시 키와 로컬 서버로 서명, 변조 거부, 업데이트 탐색, 설정 동작을 시험한다.
  매번 새 번들 ID로 임시 앱을 만들어 다운로드부터 종료 시 교체와 새 버전 실행까지 확인한다. 설치된 OpenDeck은 유지한다.
- 첫 출시 전에는 별도 테스트용 피드와 별도 번들 ID를 사용해 두 개의 서명·공증된 빌드 간 실제 설치를 확인한다.
  macOS 26과 27에서 새 설치, 기존 설정 유지, 앱 재실행, 덱 재연결, USB 및 포트 반환을 확인한다.
- 최신 버전, 구버전, 지원 범위 밖 OS, 네트워크 중단, 권한 거절, 설치 연기, 미저장 상태에서의 취소도 확인한다.
- 0.1.1과 로컬 빌드는 업데이트 기능이 없으므로 배포용 앱을 한 번 직접 설치해야 한다.

### 공개

배포할 커밋이 원격 저장소에 존재해야 한다. 아래 명령은 실제로 GitHub Release를 공개하므로
검증을 마친 뒤에만 버전을 명시해 실행한다.

```sh
./packaging/macos/release.sh publish v0.2.0
```

공개 대상은 `blackjune67/OpenDeck`이다. 초안에 DMG, appcast.xml, SHA256SUMS를 올린다.
다시 다운로드해 비교한 뒤 Latest로 공개하고 [고정 피드 주소](https://github.com/blackjune67/OpenDeck/releases/latest/download/appcast.xml)를 확인한다.
첫 공개 전에는 이 주소가 404를 반환한다. [GitHub 최신 릴리스 링크 규칙](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases)

동시에 두 배포를 실행하지 않는다. 실패하면 GitHub에서 초안인지 이미 공개됐는지 확인한다.
공개된 파일은 바꾸지 않는다. 문제가 있다면 직전 정상 릴리스를 Latest로 돌리고 더 높은 버전으로 수정한다.
이미 설치된 앱은 자동으로 다운그레이드되지 않는다. 공증 전환 이후에는 모든 Latest 릴리스에 서명된 피드를 포함해야 한다.
지원 OS나 채널이 나뉘면 현재 단일 항목 피드 대신 여러 버전을 포함하는 피드로 변경한다.
