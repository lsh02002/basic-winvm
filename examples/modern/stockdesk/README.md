# StockDesk — basic-winvm 기능 검증용 재고·판매 프로그램

basic-winvm에서 현재 구현한 현대 BASIC 문법으로 만든 콘솔 프로그램입니다.
아직 Windows GUI 위젯, DB 저장, List/Dictionary는 구현 전이므로, 메뉴와 한 품목의 재고를 메모리에서 관리합니다. 자동 테스트는 여러 객체를 생성합니다.

## 설치

ZIP의 `examples` 폴더를 기존 basic-winvm 프로젝트 루트에 병합합니다.
Rust 소스나 Cargo.toml은 덮어쓰지 않습니다.

## 실행

PowerShell에서 basic-winvm 루트로 이동한 뒤:

```powershell
cargo run -- examples/modern/stockdesk/main.bas
```

초기값: P-001 Notebook, 개당 125.5, 재고 10개.

- 1: 조회
- 2: 입고
- 3: 판매 (영수증 표시)
- 4: 판매 합계 / 재고 보고
- 0: 종료

예시: 2 → 5 → 3 → 3 → 4. 재고 12개, 판매 합계 376.5, 재고 가치 1506.
이후 3 → 100이면 "Insufficient stock" 오류가 Catch에서 처리됩니다.

## 자동 검사

```powershell
cargo run -- examples/modern/stockdesk/selftest.bas
```

예상 결과: 33개 PASS 및 ALL CHECKS PASSED: 33.
실패 시 Throw로 종료하여 실패한 검사명을 알려줍니다. 입력 없이 실행합니다.

`expected-selftest.txt`는 기대 출력입니다. Windows PowerShell 스크립트로 자동 비교하려면:

```powershell
.\examples\modern\stockdesk\run-tests.ps1
```

이 스크립트는 33개 기능 검사, 메뉴 자동 시나리오, Legacy 키워드 확인을 수행합니다.
스크립트 실행이 제한되면 위 cargo 명령으로 직접 실행하면 됩니다.

메뉴 입력 자동 재생:

```powershell
Get-Content examples/modern/stockdesk/menu-input.txt | cargo run -- examples/modern/stockdesk/main.bas
```

Legacy 호환성:

```powershell
cargo run -- --legacy examples/modern/stockdesk/legacy_smoke.bas
```

예상 출력: 14

## 테스트 항목

- 줄 번호 없는 현대 문법, Lexical Scope / Block, 명시적 Dim과 Const
- Integer, Double, String, Boolean
- Sub, Function, 매개변수 및 반환값, 재귀 Call Frame
- Type, Struct 및 값 복사
- Module, Import 및 중복 import 방지
- Class, New, 독립 객체와 별칭 참조
- Property Get / Set, 읽기 전용 Property
- Event, AddHandler, RemoveHandler, RaiseEvent, AddressOf, 콜백 실행 순서 / 인자
- Try / Catch / Finally, Throw, 중첩 예외, 함수 반환 시 Finally, 이벤트 예외의 호출 스택 복구
- FOR/NEXT, WHILE/WEND, 숫자 배열
- 객체 미초기화 오류

이전 소스 점검에서 안내한 수정 사항(특히 modern_read_member의 메서드 호출, call_user_function의 null receiver 검사)을 적용한 버전을 대상으로 합니다. 누락된 경우 자동 검사가 실패할 수 있으며, 실제 컴파일러·VM 오류를 찾기 위한 의도입니다.

이벤트는 동기식입니다. 판매 후 이벤트 처리 함수가 실패하면 이미 수정된 재고는 롤백되지 않는다는 점도 검증합니다.

## 검증 범위

현재 작업 환경에 Rust 툴체인과 Cargo.toml이 없어서 실제 basic-winvm 컴파일/실행 및 예상 출력 대조는 수행하지 못했습니다. 소스 구조와 선언, 테스트 개수 및 기대 결과를 정적으로 점검했습니다.
