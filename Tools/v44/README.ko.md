# V44 백엔드 검증용 인계

[검증 시점 화면](gallery.html) · [V43 근거 재검토](../../Docs/superpowers/research/v44/research.ko.md) · [English](README.md)

선택적으로 실행하는 독립 실험판이다. 기본 엔진, 정식 웹 화면, 저장 형식과 Tauri에는 적용하지 않는다. V44 실행판은 백업 커밋 737cc8c553ed789f0afd220db53d0ce962bb1b7b의 Rust 소스에 binding/operations.rs 조회만 추가한 구성이다. 현재 개발 중인 엔진에 적용할 때는 조회 자료형과 명령의 호환성을 먼저 확인한다. 엔진 전체를 덮어쓰지 않는다.

## 실행

Node 22 이상, npm, Git LFS, tar, Rust 1.99.1과 wasm32-unknown-unknown, wasm-bindgen-cli 0.2.100이 필요하다. 저장소 루트에서 실행한다. 다른 버전이 설치되어 있으면 환경 변수 WASM_BINDGEN에 정확한 실행 파일 경로를 지정한다.

```powershell
git fetch origin backup/2026-12-16-main
git lfs pull --include="Tools/v44/**"
npm ci --prefix web
Set-Location Tools/v44
node prepare.cjs
node server.cjs --test
```

준비 스크립트는 고정 커밋의 engine과 번역 소스를 .snapshot에 풀고 별도 WASM을 만든다. 준비 후 Windows에서는 Play-V44.cmd로도 실행할 수 있다. 서버는 127.0.0.1의 47644 포트를 사용한다. 종료할 때 Ctrl+C를 누른다. 별도 터미널에서 아래 명령을 한 번씩 실행한다. 브라우저가 없으면 먼저 web 폴더에서 npx playwright install chromium을 실행하거나 V44_CHROMIUM에 호환 실행 파일을 지정한다.

```powershell
Set-Location Tools/v44
node check44.cjs
node facilitycheck.cjs 3
```

## 확인할 항목

- F 또는 경영 → 회사와 사업에서 신규 24종에 접근한다. 상점 등 기존 15종을 합친 명령 수는 39종이다. 인재 고용 및 육성, 세계 순위는 잠금 상태다.
- 자유 모드 500 G에서 25 G 출자 후 현금 475 G, 중복 설립 방지, 주문 취소, 예산 초과, 저장 복원을 확인한다. 출자금은 고정비가 아니다.
- 시나리오 3에서 시설 28 매입 9,645 G, 회사 출자 100 G 후 현금 20,255 G, 회사 자금 100 G와 시설 편입을 확인했다. 운영 자금 이동, 운영 모드 변경, 의뢰 허용, 토지 매입·매각, 1→2단계 확장과 길드 가입을 확인했다. 이 수치는 고정 버전의 재현 사례다.
- 도로·로비는 미리보기까지, 환전·선박·공매도 면허는 자격 거절까지 확인했다. 경매 낙찰, 업종 전환, 창고 이동, 공시 조정, 선단 거래, 공매도와 상환 등은 성공 경로 검증이 남았다. 화면에 진입했다는 사실과 실제 체결을 구분한다.
- 백엔드에서는 조회 전후 상태 불변성, 주문 미리보기·실행·소유·장부 일치, 적격 자산 필터와 타인 자산 노출, 잔여 원가, 출자 0 허용, 주문 시점과 이동 규칙을 확인한다. 이 실험판의 상품 주문은 다음 주에 정산되고 여행은 자동 진행된다.
- 자료는 로컬 검증 전용이다. 에셋의 배포 권리와 출시 승인은 별도 검토 대상이다. 스크린샷은 원 실행의 증거이며 재검증 이미지는 .snapshot에 기록된다.
