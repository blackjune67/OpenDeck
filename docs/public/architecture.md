# OpenDeck 아키텍처 규칙

새 기능을 추가하거나 기존 코드를 나눌 때 적용합니다. 작업할 경로의 상위 폴더부터 해당 폴더까지 `AGENTS.md`를 함께 읽습니다. 기능별 계획에서 파일 이름과 책임을 더 구체적으로 정할 수 있습니다.

## Rust 모듈을 나누는 기준

1. 하나의 책임으로 충분하면 `name.rs`로 시작합니다. 다른 이유로 변경되는 코드가 섞이거나 따로 테스트할 경계가 생기면 역할별로 나눕니다.
2. 첫 하위 파일을 만들 때 `name.rs`를 `name/mod.rs`로 옮깁니다. 하위 파일은 같은 폴더에 둡니다. 새 코드에서 `name.rs`와 `name/`을 병행하지 않습니다.
3. 부모의 `mod name;` 선언과 기존 호출 경로를 유지합니다. `mod.rs`에는 하위 모듈 선언, 공개할 타입과 함수의 재노출, 하위 모듈 조합을 둡니다. 내부 구현은 기본적으로 비공개로 두고 필요한 범위만 엽니다.
4. 짧은 단위 테스트는 구현 곁의 `#[cfg(test)] mod tests { … }`에 둘 수 있습니다. 테스트가 커지거나 여러 하위 모듈을 함께 검증하면 `name/tests.rs`에 두고 `name/mod.rs`에서 `#[cfg(test)] mod tests;`로 연결합니다. CLI, HTTP 같은 외부 계약은 루트 `tests/`에서 검증합니다.
5. 이동 시 경로에 의존하는 `include_str!`, `include_bytes!`, 테스트와 문서 링크를 확인합니다. 관련 없는 모듈까지 일괄 이동하지 않습니다.

[Claude 상태줄 모듈](../../src/integrations/claude_statusline/mod.rs)은 폴더 구성의 예입니다. 상위 모듈은 상태줄 입력과 캐시를 다루고 [connection.rs](../../src/integrations/claude_statusline/connection.rs)는 연결과 복원 작업을 맡습니다.

기존 `src/deck.rs`와 `src/system/screen.rs`는 같은 이름의 폴더와 함께 쓰입니다. 이 구조는 그대로 빌드되며, 해당 모듈을 구조적으로 개편할 때 위 규칙으로 전환합니다. 작은 수정에 파일 이동을 끼워 넣지 않습니다.

## 책임과 의존 방향

| 위치 | 맡는 일 | 지켜야 할 경계 |
| --- | --- | --- |
| `src/main.rs`, `src/cli.rs` | 시작 모드 선택, 인자 검증, 조립 | 기능별 계산과 수집은 해당 모듈에 위임합니다. |
| `src/features/<기능>/` | 모델, 식별자, 기본값, 계산과 선택 규칙 | 순수 규칙은 공급자 응답 형식, HTTP, 파일, HID, UI에 의존하지 않습니다. 시간과 외부 데이터는 입력으로 받습니다. |
| `src/integrations/<공급자 또는 기능>/` | 외부 요청, 원본 응답 변환, 조회 캐시 | 외부 형식을 기능 모델로 변환합니다. 화면 배치, 탐색 상태, 설정 저장을 결정하지 않습니다. |
| `src/app/` | 입력 해석, 상태 전이, 실행 의도 생성 | 실제 네트워크 요청, 기기 출력, 외부 명령 실행은 런타임에 위임합니다. |
| `src/runtime/` | 의도 실행, 갱신 일정, 작업 중복 방지, 결과 반영 | 느린 I/O는 백그라운드로 보냅니다. 결과를 적용하기 전에 현재 설정과 요청 대상을 확인합니다. |
| `src/presentation/` | 앱 상태와 기능 모델로 타일과 와이드 화면 구성 | 렌더링 중 조회하거나 설정을 변경하지 않습니다. 입력과 안내 문구는 같은 규칙을 씁니다. |
| `src/system/`, `src/deck/` | OS 연동, HID 입출력, 프레임 전송 | 전송이 완료된 프레임만 대시보드에 게시합니다. |

새 기능의 순수 모델과 규칙은 여러 계층이 가져다 쓸 수 있습니다. 역방향 참조나 순환 의존이 생기면 공통 모델을 분리하거나 필요한 값이나 함수를 주입합니다. 이미 자체 공급자와 렌더러를 갖춘 [usage](../../src/features/usage/AGENTS.md)는 기존 경계를 유지합니다. 공급자 I/O를 순수 계산 코드에 섞지 않습니다.

### 설정과 대시보드

- Rust가 저장된 설정과 기기 상태를 소유합니다. 웹은 편집 초안을 유지하고 변경 경로만 전송합니다. 서버가 검증과 저장을 마친 뒤 앱 상태에 적용합니다. 기존 파일을 읽는 호환 처리와 새 입력 검증을 구분합니다.
- `src/dashboard/domain/`은 도메인 내부만 참조합니다. `application/`은 도메인과 응용 계층만 참조하고 저장과 조회는 포트로 위임합니다. 두 계층에서 허용하는 외부 의존은 `std`와 `serde_json`뿐입니다. 직접 I/O, 시스템 시각, HTTP 타입을 사용하지 않습니다.
- 다른 계층의 규칙이 필요하면 [dashboard/mod.rs](../../src/dashboard/mod.rs)에서 [Rules](../../src/dashboard/domain/mod.rs) 또는 스키마에 연결합니다. HTTP와 파일 처리는 `adapters/`에 둡니다. 외부 API 지연이 기기 입력을 막지 않게 합니다.
- React 의존 방향은 `app → features → shared → domain`입니다. 중간 계층을 건너뛸 수 있습니다. 서로 다른 기능 사이의 직접 import를 피하고, 공유 UI는 `shared/`, 순수 계산은 `domain/`에 둡니다. 도메인에서는 React, 브라우저 API, 네트워크, 저장소를 사용하지 않습니다.
- 기존 화면의 초안 소유자와 쿼리 키를 재사용합니다. 설정 기본값이나 공급자 목록을 UI에 다시 정의하지 않습니다. 기기와 대시보드의 번역 경로를 각각 확인합니다.

### 적용 예시: 증시 기능

| 경로 | 책임 |
| --- | --- |
| `src/features/market/{mod,model,views,settings,catalog}.rs` | 보기 ID와 순환 순서 분리, 선택 규칙, 기본값, 지표 정의 |
| `src/integrations/market/{mod,naver,parser,cache}.rs` | 네이버 요청과 응답 변환, 같은 요청의 중복 방지와 캐시 공유 |
| `src/presentation/market.rs` | 기기에서 보이는 칸과 와이드 정보 구성 |
| `src/dashboard/domain/settings.rs` | 설정 스키마와 주입된 규칙을 이용한 입력 검증 |
| `dashboard_ui/src/features/settings/market/`, `dashboard_ui/src/domain/marketSettings.js` | 증시 편집 UI와 순수 편집 규칙 분리 |

`VIEWS`는 고정 보기 ID와 캐시 인덱스의 대응을 유지합니다. 사용자가 변경하는 순서는 `Settings::views`에만 반영합니다. 수집과 표시는 같은 모델을 사용합니다.

## 검증

| 변경 | 확인 방법 |
| --- | --- |
| Rust 모듈 이동과 분리 | `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D clippy::correctness`, `cargo test --locked --all-targets` |
| Rust 대시보드 경계 | `cargo test --locked --test architecture --test dashboard_http` |
| React 의존 방향 | `(cd dashboard_ui && node --test tests/architecture.test.mjs)` |
| 대시보드 소스 | `(cd dashboard_ui && npm test && npm run build)` 후 생성된 `dashboard_dist/`를 함께 검토합니다. |

자동 검사는 [Rust 대시보드 경계](../../tests/architecture.rs)와 [React import 규칙](../../dashboard_ui/tests/architecture.rules.mjs)을 검사합니다. 모듈명, 파일별 책임, 조회와 렌더링 분리는 변경 내역을 직접 검토합니다. 개인 설정이나 실제 외부 서비스에 의존하지 않는 테스트를 작성합니다.
