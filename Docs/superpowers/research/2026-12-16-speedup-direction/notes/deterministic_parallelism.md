# 결정론적 병렬화 (네이티브 Steam 데스크톱) — 조사 노트

조사일: 2026-12-16. 범위 변경 반영: 브라우저/wasm 빌드는 폐기되어 WebAssembly 항목은 제외하고, 5절을 Steam 하드웨어의 네이티브 스레딩과 백그라운드 스레드 시뮬레이션으로 대체했다. 모든 "Cited Findings"는 이번 조사에서 실제로 열어 본 출처에 근거한다. 열어 보지 못한 문헌은 각 절의 Gaps에 "미검증 단서"로만 적었다.

## 1. 패턴: 병렬 계획 / 순차 커밋, 결정론적 리덕션, 에이전트별 RNG, 해시맵·부동소수점 순서 의존 제거

### Takeaway
비트 동일 결정론을 유지하는 표준 형태는 "읽기 전용 평가를 병렬로 돌려 에이전트별 버퍼에 쓰고, 고정된 순서로 직렬 적용"이며, Paradox(EU4/CK3/Victoria 3)와 Blelloch의 deterministic reservations가 같은 구조다. 깨지는 지점은 (a) 전역 RNG, (b) 비결합 리덕션(부동소수점 합), (c) 스레드 수에 따라 달라지는 분할·순서 세 가지로 좁혀진다.

### Cited Findings
- Blelloch 외(PPoPP 2012)의 정의: 프로그램이 "internally deterministic"이려면 임의 입력에 대해 유일한 trace(의존 DAG + 각 노드의 연산·인자·반환값)가 있어야 하며, 이는 고정 스케줄을 뜻하지 않고 DAG와 일관된 어떤 스케줄도 허용한다 — [Blelloch, Fineman, Gibbons, Shun, "Internally Deterministic Parallel Algorithms Can Be Fast", PPoPP 2012](https://jshun.csail.mit.edu/determ.pdf)
- 같은 논문의 "deterministic reservations": 각 반복을 reserve 단계와 commit 단계로 나누고, 라운드마다 미처리 반복의 prefix를 잡아 reserve를 병렬로, 이어서 commit을 병렬로 실행한다. 충돌한 반복은 다음 라운드에 재시도하며, "as long as the operations commute within the reserve and commit phases and the prefix size is selected deterministically, the computation is internally deterministic (the same iterates always fail)" — [Blelloch et al. 2012](https://jshun.csail.mit.edu/determ.pdf)
- EU4의 실제 구현: `UpdatePrivateOnly()`(무엇이든 읽되 자기 private 저장소에만 씀)와 `UpdateSelfDontReadOthers()`(private 값을 public 필드로 복사, 형제 객체는 읽지 않음)를 두 번의 병렬 패스로 돌린 뒤 직렬 패스를 수행. 저자는 이를 순수 함수 + "some form of local double buffering"에 비유 — [Mathieu Ropert, "What makes a game tick? Part 6 - Threading Models", 2025-07-15](https://mropert.github.io/2025/07/15/making_games_tick_part6)
- CK3의 구현: 컬렉션마다 짝이 되는 임시 데이터 벡터를 두고 `PreUpdate()`(병렬, 임시 버퍼에만 기록)에서 무거운 계산을 한 뒤 `Update()`에서 적용. "When possible, do the heavy work in `PreUpdate()` then copy/apply the results in `Update()`." PreUpdate가 가시 상태를 바꾸지 않으므로 게임 상태 락 없이 렌더링과 동시에 돌 수 있다 — [Ropert 2025, Part 6](https://mropert.github.io/2025/07/15/making_games_tick_part6)
- CK3 모델의 결정론 보장: "Entities within a system are guaranteed to be updated in a deterministic sequential order"; read-lock 구간은 gamestate의 "private" 데이터만 수정 가능, write-lock 구간은 무엇이든 수정 가능, "Try to keep most of the update in the first part" — [Ropert, "Multi Threading Model in Paradox Games: Past, Present and Future", ACCU 2023 슬라이드 48–52](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- Victoria 3: employment 업데이트를 병렬 pre-step과 직렬 부분으로 분리(팝 생성·삭제, 스크립트 실행 같은 전역 연산은 병렬 불가). 병렬 실행 순서가 멀티플레이 out-of-sync를 일으키지 않도록 정렬 단계를 둔다("to avoid issues with parallel execution order causing out of syncs between game clients in multiplayer games") — [Paradox, "Victoria 3 Dev Diary #76 - Performance" (Tech Lead Emil, 날짜 표기 "22-02-23")](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Victoria 3: modifier 노드를 의존성별 배치로 묶어 각 배치가 이전 배치에만 의존하게 한 뒤 배치 내부를 병렬화. 2022년 초 성능 개선의 주요 요인 — [Victoria 3 Dev Diary #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- 전역 RNG가 병렬화의 직접 장애물이라는 실례: Factorio 2.0에서 selector combinator만 예외적으로 손이 갔는데 이유는 "could no longer use a global random generator" — [Factorio Friday Facts #421 "Optimizations 2.0", 2024](https://factorio.com/blog/post/fff-421)
- OpenTTD 멀티스레딩 패치 논의: 타일 루프가 RNG를 호출하므로 호출 순서가 1코어와 16코어 머신에서 달라진다는 지적. OpenTTD의 desync 검출 체크섬은 게임 로직 RNG 상태 자체 — [tt-forums "Multithreading patch"](https://www.tt-forums.net/viewtopic.php?p=1078418); [OpenTTD docs/desync.md](https://andythenorth.github.io/OpenTTD/docs/desync.html)
- 카운터 기반 RNG: Salmon, Moraes, Dror, Shaw, "Parallel random numbers: as easy as 1, 2, 3"(SC11, Best Paper). 키가 붙은 카운터 변환으로 난수를 만들므로 상태가 거의 필요 없고, 모든 생성기가 TestU01 BigCrush를 통과하며 최소 2^64개의 독립 병렬 스트림을 제공. Threefry는 Threefish 블록 암호의 라운드 축소판, Philox는 정수 곱셈 + Feistel 구조 — [Salmon et al. SC11 PDF](https://users.cs.utah.edu/~hari/teaching/bigdata/random123sc11.pdf); [Random123 레퍼런스 구현](https://github.com/DEShawResearch/random123); [Wikipedia: Counter-based RNG](https://en.wikipedia.org/wiki/Counter-based_random_number_generator)
- 부동소수점 리덕션: rayon 1.12.0 문서는 `reduce`에 대해 "the order in which `op` will be applied to reduce the result is not fully specified"이므로 `op`가 결합적이어야 하고 아니면 "the results will be non-deterministic"이라고 명시. `sum`/`product`는 연산자가 진짜 결합적이지 않으면 "not fully deterministic"이며 "(as is the case for floating point numbers)"라고 적혀 있다. `fold`는 "The number of results is nondeterministic, as is the point where the breaks occur." — [rayon 1.12.0 `ParallelIterator` docs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)
- 스레드 수 의존이 실제로 desync를 낸 사례: Factorio FFF #415는 CPU 코어 수가 다른 머신 사이에서만 재현되는 desync를 보고. 개발자는 결정론적 멀티스레딩이 어렵다고 쓰며 근본 원인이 2017년부터 게임에 있었고 네 가지 조건이 겹쳐야 드러났다고 설명 — [Factorio Friday Facts #415 "Fix, Improve, Optimize", 2024-06](https://direct.factorio.com/blog/post/fff-415)

### Inferences
- 이 엔진의 "회사별 계획(읽기 위주) → 시장·원장 순서 적용" 구조는 EU4/CK3의 PreUpdate/Update 및 deterministic reservations의 reserve/commit과 그대로 대응된다. 계획 단계가 (1) 턴 시작 스냅숏만 읽고 (2) 회사 인덱스로 색인된 자기 슬롯에만 쓰며 (3) 커밋이 회사 ID 오름차순 단일 스레드라면, 결과는 스레드 수와 무관하게 순차 실행과 비트 동일하다(Blelloch의 internal determinism 조건을 만족).
- 정수/고정소수점 덧셈은 결합·교환 법칙이 정확히 성립하므로(오버플로 처리 방식이 동일하다는 전제), 병렬 합산도 비트 동일하다. 위험은 f64 합산, 포화/체크 연산이 섞인 누산, 그리고 "먼저 찾은 것" 류(`find_any`) 뿐이다. 부동소수점이 남아 있는 리덕션은 인덱스 순서로 모은 뒤 직렬로 접어야 한다.
- RNG는 `(seed, turn, agent_id, purpose, counter)`를 키로 쓰는 카운터 기반 또는 에이전트별 고정 스트림이어야 한다. 단, 기존 단일 순차 RNG를 교체하면 같은 시드의 결과가 바뀌어 **세이브 호환·골든 테스트가 깨진다** — 결정론을 약화시키지는 않지만 "기존 결과 재현"은 약화시키므로 소유자 승인 사항이다. 계획 단계가 RNG를 전혀 쓰지 않는다면 이 문제는 생기지 않는다.
- 해시맵: 반복 순서가 결과에 들어가는 곳은 병렬화 이전에도 위험 요소다. 병렬 계획 단계에서는 "읽기 전용 조회"만 하고, 순서가 필요한 곳은 정렬된 Vec/BTreeMap/인덱스 맵을 쓰는 것이 위 패턴들의 공통 전제다(이 문장은 추론이며 아래 Gaps 참조).
- Victoria 3의 "의존성 배치" 기법은 회사 간 계획이 서로의 결과를 읽어야 할 때의 일반 해법이다: 의존 그래프를 레벨로 나누고 레벨 내부만 병렬화.

### Gaps
- Rust `HashMap`의 반복 순서 비결정성(SipHash 랜덤 시드)과 `BTreeMap`/`IndexMap` 대안에 대한 1차 출처는 이번에 열어 보지 않았다(널리 알려진 사실이지만 미인용).
- 분할 가능(splittable) RNG(SplitMix, Steele·Lea·Flood OOPSLA 2014; Claessen·Pałka 2013)와 Rust의 `rand_chacha` `set_stream`/`set_word_pos`, Philox Rust 크레이트 현황은 검증하지 못했다 — 미검증 단서.
- Glenn Fiedler(Gaffer on Games)의 "Floating Point Determinism" 글은 열어 보지 못했다 — 미검증 단서.
- 결정론적 부동소수점 합산(pairwise/Kahan 고정 트리, ReproBLAS)의 수치 자료는 찾지 않았다.

## 2. 문헌: PDES, 결정론적 병렬 프로그래밍, 결정론적 ABM 병렬화

### Takeaway
"내부 결정론"을 강제해도 성능 벌금은 작다는 것이 Blelloch 외의 핵심 결과다(32코어에서 대부분 16배 이상, 1스레드에서 순차 대비 최대 약 2배 느림). ABM 프레임워크의 보고치는 8 vCPU에서 6.5배 수준이지만 그것은 다수 독립 실행의 병렬화이지 단일 실행 내부 병렬화가 아니다.

### Cited Findings
- Blelloch 외 2012: "We achieve speedups of up to 31.6 on 32 cores with 2-way hyperthreading (for sorting). Almost all our speedups are above 16." 순차 구현 대비 1코어 성능은 "slightly faster on one core (sorting) to about a factor of 2 slower (spanning forest)" — [Blelloch et al., PPoPP 2012](https://jshun.csail.mit.edu/determ.pdf)
- 같은 논문 Table(1스레드 / 64 하이퍼스레드 / 배율): sampleSort 2.812s / 0.089s / 31.6×; deterministicHash 1.034 / 0.042 / 24.62×; deterministicBFS 7.136 / 0.314 / 22.73×(serialBFS 3.966s); deterministicSF 6.016 / 0.326 / 18.45×(serialSF 2.653s); deterministicMIS 0.782 / 0.054 / 14.48×(serialMIS 0.501s); deterministicDelaunay 80.35 / 3.87 / 20.76×(serialDelaunay 56.95s) — [Blelloch et al., PPoPP 2012](https://jshun.csail.mit.edu/determ.pdf)
- 같은 논문: MIS에서는 결정론적 버전이 락 기반 비결정론 버전보다 오히려 빠르다(1스레드에서 비결정론 버전이 순차 대비 약 1.6배 느림). 결론: "the performance penalty of internal determinism is quite low" — [Blelloch et al., PPoPP 2012](https://jshun.csail.mit.edu/determ.pdf)
- Bocchino, Adve, Adve, Snir, "Parallel Programming Must Be Deterministic by Default"(HotPar 2009): 비결정론은 프로그래머가 명시적으로 선언할 때만 허용해야 한다는 주장. 런타임 접근의 약점으로 overhead, complexity, opaque performance, weak guarantee를 들고 언어 차원 메커니즘이 필수라고 봄. Deterministic Parallel Java는 힙을 region으로 나누고 메서드에 region 읽기/쓰기 effect를 주석으로 달아 결정론을 컴파일 타임에 보장 — [HotPar 2009 논문](https://static.usenix.org/event/hotpar09/tech/full_papers/bocchino/bocchino_html/); [발표 슬라이드](https://usenix.org/legacy/events/hotpar09/tech/slides/bocchino.pdf); [DPJ, Microsoft Research 페이지](https://www.microsoft.com/en-us/research/?p=182181)
- Galois: Nguyen, Lenharth, Pingali, "Deterministic Galois: on-demand, portable and parameterless", ASPLOS 2014, pp. 499–512, DOI 10.1145/2541940.2541964 (서지만 확인) — [서지 정보](https://bibtex.github.io/ASPLOS-2014-NguyenLP.html)
- Blelloch 외의 Galois 비교: Galois-Delaunay 114.116s → 39.36s(2.9×) 대 deterministicDelaunay 20.76×; Galois-ST 12.39s → 1.136s(10.91×) 대 deterministicSF 18.45× — [Blelloch et al., PPoPP 2012](https://jshun.csail.mit.edu/determ.pdf)
- PDES: Fujimoto, "Parallel Discrete Event Simulation", CACM 33(10), 1990년 10월, pp. 30–50. 보수적 방식은 null message 부하, 낙관적 방식(Time Warp)은 타임스탬프가 수신자 로컬 시계보다 이른 메시지를 인과 오류로 보고 저장된 상태로 롤백한다. 한 Time Warp 변형 논문은 64프로세서에서 최대 56.8배를 보고하면서 상태 저장 오버헤드가 "a significant stumbling block"이라고 적음(검색 요약 수준, 저자 미확인) — [Fujimoto 1990 사본](https://eecs.ceas.uc.edu/~paw/classes/ece975/sp2011/papers/fujimoto-90.pdf); [Utah 소장 Time Warp 논문](https://collections.lib.utah.edu/dl_files/a1/91/a1914a99135305b07d3ecd1d9823d4fe72774104.pdf)
- krABMaga(Rust ABM): Antelmi 외, "Reliable and Efficient Agent-Based Modeling and Simulation", JASSS 27(2) 4, 2024-03-31. 모델 캘리브레이션 실험(c4.2xlarge, 8 vCPU): 순차 7,459 s/세대 → 병렬 8 vCPU 1,149 s(6.5×) → 분산 16 vCPU 12.9× → 32 vCPU 25.1× → 64 vCPU 48× → 128 vCPU 92×(본문은 96×라고 써서 표와 불일치). 이는 다수 시뮬레이션 실행을 나눠 돌린 결과다 — [JASSS 27(2) 4](https://jasss.soc.surrey.ac.uk/27/2/4.html)
- krABMaga는 `check_reproducibility!` 매크로로 같은 시드의 두 실행이 정확히 같은 결과를 내는지 검증하지만, 병렬/분산 실행에 대한 일반적인 결정론 보장은 논문에 없다 — [JASSS 27(2) 4](https://jasss.soc.surrey.ac.uk/27/2/4.html)
- krABMaga의 `parallel` 기능은 한 스텝 안의 에이전트 스케줄링을 병렬화; 살레르노 대학의 후속 논문(CEUR-WS Vol-4124)은 엔진 코어를 ECS로 재구성해 에이전트가 많고 상호작용이 복잡할 때 병렬 효율이 크게 높다고 보고(수치 미확인) — [krABMaga GitHub](https://www.Github.com/krABMaga/krABMaga); [CEUR-WS Vol-4124 paper43](https://ceur-ws.org/Vol-4124/paper43.pdf)
- FLAME GPU 2: Richmond 외, Software: Practice and Experience 53(8), 2023, pp. 1659–1680, DOI 10.1002/spe.3207. 수백만 에이전트 벤치마크에서 기준 GPU 구현 대비 3.5배(앙상블)와 10배(모델 내 동시 실행). 자원 경쟁을 서브모델로 해소하지 않으면 병렬 환경에서 race condition이 생긴다고 서술, Sugarscape를 최대 1,600만 에이전트로 실행 — [White Rose eprint 199416](https://eprints.whiterose.ac.uk/199416/)

### Inferences
- 문헌이 일관되게 말하는 것: 결정론은 "스케줄을 고정"해서가 아니라 "스케줄과 무관하게 같은 trace가 나오도록 자료 접근을 구조화"해서 얻는다. 이 엔진에는 Time Warp(롤백·상태 저장) 같은 낙관적 PDES가 과하다 — 턴 기반 동기 스텝 모델은 이미 전역 장벽(턴 경계)이 있으므로 phase 내부 데이터 병렬화만으로 충분하다.
- deterministic reservations는 "커밋 단계까지 병렬화"하고 싶을 때의 다음 단계 후보다(예: 서로 다른 시장에만 닿는 주문은 병렬 커밋). 다만 재시도 라운드가 생기므로 1스레드 오버헤드(논문 기준 1.0–2.3배)를 감수해야 하고, 4–8코어에서는 이득이 줄어든다. 1차 목표로는 부적합.
- FLAME GPU 2의 "자원 경쟁 = race" 지적은 이 엔진의 시장 체결과 같은 문제다. 문헌상 해법은 (a) 직렬 커밋, (b) 결정론적 우선순위에 따른 반복적 충돌 해소 둘뿐이다.

### Gaps
- Repast HPC, D-MASON의 스케일링 수치는 이번 조사에서 출처를 열지 못했다 — 신뢰할 수 있는 수치 없음으로 처리.
- Deterministic Galois의 결정론 오버헤드 수치, DPJ의 속도 향상 수치는 원문을 읽지 못했다.
- Jefferson "Virtual Time"(TOPLAS 1985) 원문 미확인. ACM TOMACS/PADS의 최근(2023–2026) 결정론 ABM 논문은 찾지 못했다.
- krABMaga ECS 논문과 분산 논문(CEUR-WS Vol-3785)의 구체 배율 미확인.

## 3. Rust 실무: rayon, scoped threads, Bevy ECS, crossbeam

### Takeaway
rayon은 "인덱스 순서로 수집 후 직렬 처리"만 쓰면 스레드 수와 무관한 결과를 주지만, `reduce`/`sum`/`fold`/`find_any`는 문서상 비결정 요소가 있어 정수 결합 연산이 아닌 한 금지해야 한다. Bevy ECS는 기본 시스템 실행 순서가 비결정적이라 결정론 엔진의 스케줄러로 그대로 쓰기 어렵다.

### Cited Findings
- rayon 1.12.0: `reduce`의 적용 순서는 미지정이며 비결합 연산은 비결정 결과; `sum`/`product`는 부동소수점에서 "not fully deterministic"; `fold`는 결과 개수와 분할 지점이 비결정 — [rayon `ParallelIterator` docs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)
- rayon: `find_any`가 반환하는 항목은 "may not be the first one in the parallel sequence which matches"; `find_first`는 순차적으로 첫 번째 일치 항목을 찾는다 — [rayon `ParallelIterator` docs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)
- rayon 문서의 `collect` 예제는 `0..100` 병렬 collect 결과가 순차 결과와 같음을 assert하며, `IndexedParallelIterator::collect_into_vec()`는 원소 수를 정확히 알고 할당한다 — [rayon `ParallelIterator` docs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)
- 실사용 증상: collect 후 합산한 값과 병렬 이터레이터에 직접 `sum`한 값이 다르다는 Stack Overflow 질문; 원인은 work-stealing으로 연산 결합 순서가 달라지는 것 — [Stack Overflow 미러 "rayon: why do the two ways of sum give different results"](https://kiwix.lema.org/stackoverflow.com_en_all_2023-11/questions/74750269/rayon-why-do-the-two-ways-of-sum-give-different-results)
- Bevy ECS: 기본적으로 시스템 실행은 병렬이며 결정론적이지 않다. 같은 데이터를 쓰거나 한쪽이 읽고 다른 쪽이 쓰는 시스템 쌍은 "system execution order ambiguity"이며, `ScheduleBuildSettings`로 보고받고 `.before()`/`.after()`/`.chain()`으로 해소한다. 순서는 프레임마다 바뀔 수 있다 — [Bevy `bevy_ecs::system` docs](https://docs.rs/bevy_ecs/latest/bevy_ecs/system/index.html); [Bevy Cheatbook: System Order of Execution](https://bevy-cheatbook.github.io/programming/system-order.html); [Bevy 예제 nondeterministic_system_order.rs](https://cocalc.com/github/bevyengine/bevy/blob/main/examples/ecs/nondeterministic_system_order.rs)
- Bevy 내부 실행 순서 모호성을 전부 제거하거나 명시적으로 침묵시키는 추적 이슈가 열려 있다 — [bevyengine/bevy #4377](https://github.com/bevyengine/bevy/issues/4377)
- 할당자: Victoria 3는 기본 할당자를 mimalloc으로 교체해 게임 내 1년 실행이 약 4% 빨라졌다(특히 Windows에서 OS 할당이 느림) — [Victoria 3 Dev Diary #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- 불균등 작업 크기: Victoria 3는 태스크가 휴리스틱 비용을 선언해 큰 국가를 따로 스케줄링. HoI4는 엔티티 수가 적어(주 835, 국가 295, 프로비전스 13,236) "Parallelizing updates by sub-system is limited by entity grain size", "System update will be as fast as the slowest entity to update, even with many cores" — [Victoria 3 Dev Diary #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance); [Ropert ACCU 2023 슬라이드 35–39](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- "Some optimizations turn out to be pessimizations"; 스레드 과다 구독은 성능을 악화시키므로 코어 수보다 많은 워커를 만들지 말 것 — [Ropert ACCU 2023 슬라이드 15, 36](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)

### Inferences
- 안전한 rayon 사용 규칙(비트 동일 보장용): (1) `par_iter().map(plan).collect::<Vec<_>>()`처럼 인덱스 있는 소스에서 Vec로 수집, (2) 커밋은 그 Vec를 직렬로 순회, (3) `reduce/sum/fold`는 정수 결합 연산에만, (4) `find_any`, `for_each` 안의 공유 변경, 채널로 결과 모으기(도착 순서 의존) 금지, (5) 청크 경계가 결과에 들어가지 않게 할 것. 인덱스 이터레이터의 collect 순서 보존은 rayon 문서의 예제와 일치하지만 이번에 읽은 범위에서는 명시적 보장 문구를 확인하지 못했으므로, 엔진 테스트로 1/2/4/8 스레드 해시 동일성을 직접 고정해야 한다.
- 회사 수가 수백~수천이고 회사당 계획 비용이 고르지 않다면 HoI4의 "가장 느린 엔티티가 상한" 문제가 그대로 나타난다. rayon의 work-stealing은 이를 완화하지만, 한 회사가 전체 계획 시간의 큰 몫을 차지하면 병렬 이득이 그만큼 깎인다.
- 계획 단계에서 회사마다 임시 Vec/HashMap을 할당한다면 멀티스레드에서 할당자 경합이 병목이 된다. 스레드별 스크래치 버퍼 재사용이 선행 조건이며, 이것은 단일 스레드 최적화로도 그대로 이득이다.
- Bevy ECS 도입은 이 엔진에 맞지 않는다: 결정론이 기본값이 아니고, 세이브 포맷·자료구조 전면 개편이 필요하다.

### Gaps
- rayon 공식 FAQ의 결정론 관련 문구, `std::thread::scope`, crossbeam의 구체 자료와 보고된 속도 향상은 열어 보지 못했다.
- Bevy `Query::par_iter`의 배치 순서·결정론에 대한 공식 문구는 확인하지 못했다.
- rayon의 스레드풀 기동·작업 분할 오버헤드(마이크로초 단위 작업에서의 손익분기)에 대한 측정 자료를 찾지 못했다.

## 4. 게임 업계 사례

### Takeaway
결정론 락스텝 게임들은 공통적으로 (1) 단일 스레드 최적화를 먼저 하고, (2) 읽기 위주 작업만 병렬화하며, (3) 쓰기가 섞인 병렬화는 메모리 대역폭·캐시 무효화 때문에 자주 실패했다. 실제 플레이 세이브에서 보고된 멀티스레딩 이득은 한 자릿수~수십 %이고, 큰 배율(14.9배)은 병렬화하기 좋은 합성 세이브에서만 나왔다.

### Cited Findings
- Factorio FFF #215(2017-11): 열차·전력망·벨트 업데이트를 병렬로 돌렸으나 "the parallel version didn't speed things up, it was actually even slower." 원인으로 캐시 무효화를 지목: 쓰기가 일어나면 "the other copies of the same page need to be invalidated and updated." 전체 업데이트 멀티스레딩은 일반 최적화가 너무 어려워진 뒤에 쓸 예비 수단으로 남김. 렌더 준비 로직은 이미 "in parallel up to 8 threads"로 잘 동작 — [Factorio FFF #215 "Multithreading issues"](https://factorio.com/blog/post/fff-215)
- Factorio FFF #421(2.0): 벨트 리더, 로보포트 물류망 읽기, 산술·선택·판정 조합기를 멀티스레드화. 성공 이유는 "belt reader is mostly a "read" operation". 결과: 플레이테스트 세이브 "about 9.5% faster"; 합성 세이브(조합기 77k, 회로망 6k)는 "running 14.9x faster while keeping a consistent 100% CPU usage"(131s → 약 8.2s) — [Factorio FFF #421](https://factorio.com/blog/post/fff-421)
- Factorio FFF #421의 실패 사례: 전력망 업데이트 멀티스레딩. 엔티티를 공유하는 망은 같은 업데이트 그룹에 넣어야 했고, 업데이트는 "memory throughput limited"여서 "all of the threads doing electric network update were waiting for memory, slowing each other"(VTune 확인). 업데이트 시간 0.5ms → 0.39ms인데 CPU 사용률은 0.5% → 15%, 세이브 전체는 빨라지지 않음. "the game needs to remain fully deterministic or a desync would happen." — [Factorio FFF #421](https://factorio.com/blog/post/fff-421)
- 같은 글의 단일 스레드 최적화 성과: 유휴 로보포트 끄기 1ms → 0.025ms/틱; 로봇을 가끔만 업데이트해 한 세이브 15%(로봇 많은 세이브 10–25% 추정); 레이더 3.6%; 램프 약 1.2ms — [Factorio FFF #421](https://factorio.com/blog/post/fff-421)
- Factorio FFF #415: 코어 수가 다른 CPU 사이에서 발생한 desync를 수정. 결정론적 멀티스레딩의 어려움을 언급 — [Factorio FFF #415](https://direct.factorio.com/blog/post/fff-415)
- Paradox 전반: 구세대(CK2 2012~)는 TBB로 주로 월드 시뮬레이션을 가속, 대부분 `parallel_for()`. "Mono thread computation only utilizes about 25% of the userbase processing power." 보드게임 유산 때문에 유닛/전투 업데이트는 "rely on sequence to be deterministic"이고 기존 게임에서 고치기 어렵다 — [Ropert ACCU 2023 슬라이드 19, 25, 32–34](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- Paradox: gamestate는 command 실행으로만 변경되고, 시간 진행도 서버가 큐에 넣는 command("tick")다. 틱은 HoI4 1시간, CK2/EU4 1일, Stellaris 하루의 일부 — [Ropert ACCU 2023 슬라이드 29–30](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- Paradox 현세대: 세션 스레드와 메인(렌더) 스레드를 분리하고 gamestate 락으로 조율. "Doesn't solve the biggest CPU bottleneck (gamestate update) out of the box". CK3 모델(시스템 단위 병렬, read/write 분리)이 가장 잠재력이 크고 "CK3 is really fast"; 신규 인력에게 가르치기 쉽지만 엔진 API가 강제하지는 않는다. Imperator는 구세대와 유사, "Victoria 3 tick is a series of tasks, but it can't run them in parallel" — [Ropert ACCU 2023 슬라이드 43–54](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- Paradox의 병렬화 도입 방식에 대한 솔직한 서술: "Sometimes it was as simple as replacing a `for()` loop by a `parallel_for()` loop and see if anything exploded." 코드베이스가 커지면 전체 gamestate에 대한 암묵적 접근(및 스크립트) 때문에 data race 부재를 검증하기 어렵다. 제안: 모든 데이터 접근을 명시적으로 만들어 컴파일 타임/assert로 검사 — [Ropert 2025, Part 6](https://mropert.github.io/2025/07/15/making_games_tick_part6)
- Victoria 3: 틱은 게임 내 6시간, 연/월/주/일/일반 틱으로 구성되고 "tick task"가 실행 주기와 의존 태스크를 선언. 가장 비싼 태스크는 employment 업데이트, pop need 캐시 업데이트, modifier 업데이트. 태스크 스레드 수는 CPU 코어 수에 따라 다름. 팝 객체 수가 비용을 좌우해 작은 팝 병합을 조정 — [Victoria 3 Dev Diary #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- Victoria 3: 캐시 값 갱신을 "daily/weekly update tasks that use as many threads as possible"로 전환; lazy 캐시는 `Get()`을 가변 연산으로 만들어 스레드 간 동기화가 필요해지는 함정 — [Ropert 2025, Part 5](https://mropert.github.io/2025/06/17/making_games_tick_part5)
- Dwarf Fortress: 50.09(2023-06-28)에서 실험적 멀티스레딩 옵션 추가, 대상은 시야(line-of-sight) 계산. 베타 게시글의 측정: 시야 최적화로 FPS 약 50%(±20), 멀티스레딩으로 약 20%(±10) — 개인 측정치이며 공식 패치 노트로 확정된 수치가 아님 — [50.09 릴리스 노트 미러](https://lemmy.world/post/848045); [DF Wiki: Lag](https://dwarffortresswiki.org/index.php/Lag)
- OpenTTD: 코어 시뮬레이션이 멀티스레드가 아닌 이유는 멀티플레이 설계 요구(하드웨어·소프트웨어가 다른 클라이언트 간 재현성) 때문이라는 개발자 포럼 설명; 빠른 멀티스레딩은 게임 로직과 네트워크 코드 대부분의 재작성이 필요하다는 의견 — [tt-forums p=1251406](https://www.tt-forums.net/viewtopic.php?p=1251406); [tt-forums p=1078424](https://www.tt-forums.net/viewtopic.php?p=1078424)
- Cities: Skylines II: Unity ECS/Burst로 멀티스레딩 이득을 얻는다고 Colossal Order가 설명(수치 없음). 출시 시 성능 문제의 주원인은 렌더링(프레임당 약 7,000 draw call)이라는 외부 분석 — [Colossal Order 뉴스](https://colossalorder.fi/?p=2200); [PC Gamer 기술 분석 기사](https://pcgamer.com/a-tech-analysis-of-cities-skylines-2-proves-its-rendering-way-too-many-polygons-making-cyberpunk-2077-look-like-minecraft-in-comparison)

### Inferences
- 업계 사례가 지지하는 순서는 요청서의 가정과 같다: 단일 스레드 알고리즘 수정 먼저(Factorio의 40배 로보포트 개선, DF의 시야 최적화가 멀티스레딩보다 이득이 큼), 병렬화는 그 다음.
- "읽기 위주 평가"는 업계에서 가장 성공률이 높은 병렬화 대상이다(Factorio 벨트 리더·조합기, CK3 PreUpdate, Victoria 3 employment pre-step). 이 엔진의 회사별 계획 단계가 정확히 그 범주다.
- 실전 이득의 현실적 기대치: 병렬화 가능한 부분이 지배적인 워크로드에서만 큰 배율이 나오고, 일반 세이브에서는 Factorio 9.5%, DF 약 20% 수준이다. 따라서 병렬화 이득은 "프로파일에서 계획 단계가 차지하는 비율"에 전적으로 좌우된다.
- Factorio 전력망 실패는 경고다: 메모리 대역폭 한계에 걸린 순회(큰 배열을 훑으며 가벼운 연산)는 스레드를 늘려도 빨라지지 않는다. 계획 단계가 CPU 바운드(후보 평가 산술)인지 메모리 바운드(큰 테이블 스캔)인지 먼저 측정해야 한다.
- 병렬화는 결정론 버그의 새 부류(코어 수 의존 desync)를 들여온다. Factorio는 2017년 도입 결함을 2024년에야 발견했다 → CI에서 스레드 수 1/2/4/8로 같은 시드의 상태 해시를 비교하는 테스트가 필수.

### Gaps
- Stellaris, EU4/HOI4의 dev diary 속 구체 속도 향상 수치는 찾지 못했다(ACCU 슬라이드는 구조만 설명, 배율 없음).
- Age of Empires 락스텝("1500 Archers on a 28.8", Bettner & Terrano 2001)과 Riot의 "Determinism in League of Legends", GDC 2024 "Cross-Platform Determinism" 슬라이드는 검색 결과에 보였으나 열어 보지 못했다 — 미검증 단서.
- Paradox 포럼 "Anatomy of a Game: Changing the Gamestate" 글은 로드 실패로 확인 불가.
- Victoria 3 Dev Diary #76의 날짜 표기 "22-02-23"는 연도 해석이 모호하다(2022 또는 2023). 1.2 대 1.1 비교 수치는 그래프로만 제공되어 읽지 못했다.
- Ropert 시리즈 Part 7–9(이중 버퍼링의 문제와 해법, 스케줄러 지연)는 존재가 확인되나 내용 미확인: [Part 9.5 링크](https://mropert.github.io/2026/10/20/making_games_tick_part9_5/).

## 5. 네이티브 스레딩: Steam 하드웨어의 코어 수와 백그라운드 스레드 시뮬레이션 (범위 변경: wasm/브라우저 빌드 폐기, Steam 데스크톱 — Windows 우선, Linux/Steam Deck 가능)

### Takeaway
2026년 11월 Steam 설문 기준 Windows 사용자의 약 85%가 물리 6코어 이상, 약 57%가 8코어 이상이지만 4코어 이하가 약 14%(Linux는 4코어가 30%)라서, 설계 기준은 "4코어에서 손해 없고 6–8코어에서 이득"이어야 한다. 시뮬레이션을 전용 백그라운드 스레드에서 돌리고 UI에는 턴 경계 스냅숏만 넘기는 구조는 Paradox 현세대 엔진의 표준이며 결정론에 영향을 주지 않는다.

### Cited Findings
- Steam Hardware & Software Survey, 2026년 11월, Windows의 물리 CPU 코어 수 분포: 2코어 2.64%, 4코어 11.53%, 6코어 27.93%, 8코어 28.98%, 10코어 6.99%, 12코어 4.91%, 14코어 4.93%, 16코어 6.07%, 20코어 2.32%, 24코어 3.12% — [Steam Hardware Survey: Physical CPUs](https://store.steampowered.com/hwsurvey/cpus/)
- 같은 설문, Linux: 2코어 4.28%, 4코어 30.48%, 6코어 20.58%, 8코어 27.20%, 10코어 2.97%, 12코어 5.10%, 14코어 1.96%, 16코어 4.99%, 20코어 0.78%, 24코어 1.31% — [Steam Hardware Survey: Physical CPUs](https://store.steampowered.com/hwsurvey/cpus/)
- 추세: 2026년 7월 설문에서 물리 8코어(27.85%)가 처음으로 6코어(27.52%)를 앞질렀고 4코어는 13.12%(Windows·Linux·Mac 합산 수치); 10월에는 8코어 28.63% — [Tom's Hardware, 2026-07 설문 기사](https://www.tomshardware.com/pc-components/16gb-gpus-and-8-core-cpus-officially-become-the-most-popular-configs-on-steam-latest-hardware-survey-shows-modern-gamings-growing-hunger-for-more-resources); [Wccftech, 2026-10 설문 기사](https://wccftech.com/october-2026-steam-hardware-survey-16-gb-ram-reclaims-top-spot-intel-gains-cpu-share-linux-approaches-4/)
- Steam Deck: AMD Zen 2 기반 APU, 4코어 8스레드, 기본 2.4 GHz·부스트 최대 3.5 GHz, TDP 4–15 W 설정 가능 — [TechPowerUp: Valve Steam Deck SoC detailed](https://techpowerup.com/284590/valve-steam-deck-soc-detailed-amd-brings-zen2-and-rdna2-to-the-table); [Tom's Hardware: AMD Aerith SoC](https://www.tomshardware.com/news/amd-aerith-soc-steady-performance-fsr-support-steam-deck)
- Paradox의 근거 수치: "Mono thread computation only utilizes about 25% of the userbase processing power"; 과다 구독은 성능을 악화시키므로 "Don't spawn more work threads than you have cores" — [Ropert ACCU 2023 슬라이드 15, 19](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- Paradox 현세대 루프: 메인 스레드(입력 처리, UI·그래픽 업데이트, 렌더)와 세션 스레드(command 처리 = 시뮬레이션)를 분리하고 양쪽이 gamestate 락을 잡았다 푼다. 전용 렌더 스레드는 최소한의 멀티스레딩을 보장하지만 gamestate 업데이트 병목은 그대로이며 뮤텍스 경합이 문제("Mutexes 😢") — [Ropert ACCU 2023 슬라이드 43–45](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- Victoria 3의 스레드 구성: Network/Session 스레드가 시뮬레이션과 플레이어 command 실행, 주 태스크 스레드(코어 수에 따라 개수 가변)가 병렬 작업, 보조 태스크 스레드가 그래픽 보조·세이브 등 비로직 작업, 메인 스레드가 UI·그래픽, 렌더 스레드가 렌더링. UI가 부분 갱신된 데이터를 읽지 않도록 gamestate 해제 지점은 틱 태스크 사이(또는 특정 단계 사이)로만 제한 — [Victoria 3 Dev Diary #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)
- 렌더 락이 틱 성능의 주요 문제이며, PreUpdate가 가시 상태를 바꾸지 않으면 gamestate 락 없이 "simultaneous to the rendering"으로 실행할 수 있다. 틱과 렌더링 사이의 이중 버퍼링으로 둘을 동시에 돌리는 방안을 제안(렌더 목표 60 FPS) — [Ropert 2025, Part 6](https://mropert.github.io/2025/07/15/making_games_tick_part6)
- 이중 버퍼 패턴: 읽기는 항상 current 버퍼에서, 쓰기는 next 버퍼로 하고 완료 시 교체 — [Nystrom, Game Programming Patterns: Double Buffer](https://www.gameprogrammingpatterns.com/double-buffer.html)
- 업데이트 스레드는 렌더에 필요한 정보만 담은 데이터 덩어리를 만들어 렌더 스레드가 소비하고 그 외 데이터는 공유하지 말라는 포럼 권고(비공식 출처) — [gamedev.net: game thread synchronization](https://gamedev.net/forums/topic/643631-game-thread-synchronization-display-game-logic/)
- 할당자: Victoria 3는 mimalloc 교체로 약 4% 향상, 기본 할당자는 OS에 위임하며 "especially on Windows this can be slow" — [Victoria 3 Dev Diary #76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance)

### Inferences
- 설문 수치의 누적(산술): Windows에서 물리 6코어 이상 약 85.3%, 8코어 이상 약 57.3%, 4코어 이하 약 14.2%. Linux의 4코어 30.48%는 Steam Deck(4C/8T) 비중이 큰 것으로 보인다(추정). 따라서 병렬 이득의 대표 기준점은 6코어와 8코어이고, 4코어(및 Deck)는 "느려지지 않을 것"이 합격선이다.
- 실효 워커 수: 시뮬레이션 스레드 1 + 렌더/UI 스레드 1–2를 빼면 6코어에서 계획 단계 워커는 4–5, 8코어에서 6–7, 4코어에서 2–3이 현실적이다. Amdahl 표(6절)의 n은 이 값으로 읽어야 한다. 16코어 이상(Windows 약 11.5%)은 직렬 커밋 비율 때문에 추가 이득이 작다.
- Steam Deck은 4–15 W 전력 한도에서 다중 스레드 부하 시 클럭이 내려가므로 스레드 증가에 따른 배율이 데스크톱보다 낮을 가능성이 크다(추정, 측정 필요).
- 스레드 수는 결과에 영향을 주면 안 되므로, 워커 수를 기기에서 자동 감지해 정하는 것은 "병렬 계획 / 순차 커밋"이 지켜지는 한 안전하다. 반대로 결과가 워커 수나 청크 경계에 조금이라도 의존하면 사용자 기기마다 다른 결과가 나오고(Factorio FFF #415 부류), 세이브·리플레이 공유와 버그 재현이 깨진다. CI의 1/2/4/8/16 스레드 해시 동일성 테스트가 출시 조건이다.
- 백그라운드 스레드 시뮬레이션 권고 구조(위 사례의 종합): (1) 시뮬레이션 상태는 시뮬레이션 스레드가 단독 소유, (2) UI → 시뮬레이션은 command 큐로만 전달하고 command는 턴 경계에서 정해진 순서로 적용(Paradox의 "gamestate는 command로만 변경" 규칙), (3) 시뮬레이션 → UI는 턴 완료 시 발행하는 불변 스냅숏/뷰 모델(Arc 교체 또는 이중 버퍼), (4) UI는 락을 오래 잡지 않고 최신 스냅숏만 읽는다. 이 구조는 UI 타이밍이 시뮬레이션 결과에 들어가지 않게 하므로 결정론을 약화시키지 않는다. **약화 지점은 command가 "도착한 실시간 순간"에 따라 다른 턴에 적용되는 경우**이며, 이는 입력의 일부(어느 턴에 적용됐는지)를 세이브/리플레이에 기록하면 해결된다.
- 락 공유 방식(Paradox식 read/write 락)보다 스냅숏 발행 방식이 Rust에서는 소유권 모델과 잘 맞고 UI 프레임 지연을 틱 길이와 분리한다. 비용은 턴마다 UI용 데이터 복사인데, 턴 기반이라 발행 빈도가 낮아 부담이 작다. 전체 상태 복제가 크면 UI가 실제로 쓰는 요약만 발행한다.
- 백그라운드 스레드화만으로는 턴 처리 시간이 줄지 않는다(체감 반응성만 개선). 10배 목표와는 별개 축이지만 위험이 가장 낮고 결정론 영향이 없으므로 병렬 계획보다 먼저 할 수 있다. 진행률 표시·취소도 이 구조에서 가능하나, 취소는 턴 경계에서만 허용해야 중간 상태가 세이브에 들어가지 않는다.
- Windows 우선 출시이므로 계획 단계의 임시 할당이 많다면 할당자 경합이 병렬 이득을 깎는다. 스레드별 스크래치 버퍼 재사용이 1순위, 전역 할당자 교체는 그 다음 검토 사항이다(할당자 교체는 결과 값에 영향이 없어야 하지만, 포인터 주소를 정렬 키나 해시로 쓰는 코드가 있다면 결정론이 깨진다 — 점검 필요).
- 플랫폼 간 비트 동일성(Windows ↔ Linux)은 스레딩과 별개 문제다. 정수/고정소수점 경로는 안전하고, f64의 사칙연산·sqrt는 IEEE 754로 동일하지만 초월함수(sin, exp, pow 등)는 libm 구현에 따라 달라질 수 있다 — 이 문장은 일반 지식에 근거한 주의이며 출처 미확보(아래 Gaps).

### Gaps
- Rust `std::thread::available_parallelism`의 문서상 주의점(논리 코어 반환, cgroup/affinity 반영 여부)과 물리 코어 수 얻는 방법은 1차 출처를 열어 보지 못했다.
- Intel 하이브리드 CPU(P/E 코어)에서 Windows 스케줄러가 rayon 워커를 E코어에 배치할 때의 성능 영향, Steam Deck에서의 스레드 수별 실측 배율 자료를 찾지 못했다. 설문의 14/20/24코어 구간은 대부분 하이브리드 CPU일 가능성이 있으나 확인하지 못했다.
- 부동소수점 초월함수의 플랫폼 간 차이에 대한 출처(Gaffer on Games, GDC 2024 "Cross-Platform Determinism")는 열어 보지 못했다 — 미검증 단서.
- Steam 설문은 자발적 표본이며 OS별 표의 열 구분은 페이지 요약 도구를 통해 읽은 값이다. 보고서에 인용하기 전 원 페이지에서 재확인을 권한다.
- 백그라운드 시뮬레이션 스레드 + 스냅숏 발행을 Rust로 구현한 결정론 게임의 공개 사례·측정치는 찾지 못했다.

## 6. Amdahl 법칙 관점: 필요한 병렬 비율, 동기화 비용, 메모리 대역폭 한계

### Takeaway
Steam 주류인 6–8코어에서 병렬화만으로 10배는 수학적으로 불가능하다(8코어 완전 병렬이라도 8배, 16코어라도 p=0.9면 6.4배). 병렬화는 단일 스레드 개선 위에 곱해지는 2–4배 승수로 보아야 하고, 그 승수는 직렬 커밋 비율과 메모리 대역폭에 의해 더 깎인다.

### Cited Findings
- 직렬 구간이 상한을 정한다는 실례: HoI4의 시스템 업데이트는 "as fast as the slowest entity to update, even with many cores" — [Ropert ACCU 2023 슬라이드 39](https://accu.org/conf-docs/PDFs_2023/XMultiThreadingModelinParadoxGamesPastPresentandFuture.pdf)
- 메모리 대역폭 한계의 실측 사례: Factorio 전력망 업데이트는 "memory throughput limited"라 스레드들이 "waiting for memory, slowing each other"; 0.5ms → 0.39ms(1.28배)에 CPU 사용률 30배 증가 — [Factorio FFF #421](https://factorio.com/blog/post/fff-421)
- 캐시 무효화(공유 페이지/라인에 대한 쓰기)로 병렬 버전이 더 느려진 사례 — [Factorio FFF #215](https://factorio.com/blog/post/fff-215)
- 결정론 구조 자체의 1스레드 오버헤드: 순차 최적 구현 대비 0.8배(더 빠름)~약 2.3배(deterministicSF 6.016s 대 serialSF 2.653s), Delaunay 1.4배, MSF 1.7배 — [Blelloch et al., PPoPP 2012](https://jshun.csail.mit.edu/determ.pdf)
- 병렬화하기 좋은 워크로드와 일반 워크로드의 격차: 같은 변경이 합성 세이브 14.9배, 실제 플레이 세이브 9.5% — [Factorio FFF #421](https://factorio.com/blog/post/fff-421)
- 8 vCPU에서 6.5배(효율 81%)가 독립 실행 병렬화의 보고치 — [JASSS 27(2) 4](https://jasss.soc.surrey.ac.uk/27/2/4.html)

### Inferences
- Amdahl 공식 S = 1 / ((1−p) + p/n) 계산(산술, 오버헤드 0 가정):

  | 병렬 비율 p | 4코어 | 6코어 | 8코어 | 16코어 | 코어 무한 |
  |---|---|---|---|---|---|
  | 0.50 | 1.60× | 1.71× | 1.78× | 1.88× | 2× |
  | 0.80 | 2.50× | 3.00× | 3.33× | 4.00× | 5× |
  | 0.90 | 3.08× | 4.00× | 4.71× | 6.40× | 10× |
  | 0.95 | 3.48× | 4.80× | 5.93× | 9.14× | 20× |
  | 0.99 | 3.88× | 5.71× | 7.48× | 13.91× | 100× |

- 10배 목표의 분해: 병렬화만으로는 불가. 예) 단일 스레드 3배 × 병렬 3.3배(8코어, p=0.8) ≈ 10배, 또는 단일 스레드 4배 × 병렬 2.5배(4코어, p=0.8). 즉 단일 스레드에서 최소 3–4배를 먼저 얻어야 병렬화가 10배를 완성하는 수단이 된다.
- 주의할 역설: 단일 스레드 최적화가 계획 단계를 줄일수록 p가 내려간다. 계획 단계가 현재 90%라도 알고리즘 개선으로 그 부분이 5배 빨라지면 새 프로파일에서 p는 약 64%가 되고, 8코어 이득은 약 2.3배로 떨어진다. 병렬화 여부는 **단일 스레드 최적화가 끝난 뒤의 프로파일**로 판단해야 한다.
- 실효 코어: 소비자 기기에서 OS·렌더·UI 스레드가 코어를 나눠 쓰므로(5절: 6코어에서 워커 4–5, 8코어에서 6–7) n은 물리 코어 수보다 작게 잡아야 하고, 하이퍼스레드는 Blelloch 표에서 보듯 코어당 배율을 거의 더하지 못한다(32코어 64스레드에서 대부분 16–25배).
- 턴당 작업이 수 밀리초 이하이면 스레드풀 깨우기·작업 분할 비용이 이득을 잠식한다. 병렬 구간은 턴당 한두 번의 큰 덩어리(계획 단계 전체)로 잡고, 회사 수가 임계치 미만이면 직렬 경로로 떨어지게 하는 것이 합리적이다 — 두 경로의 결과가 비트 동일해야 하므로 이 분기 자체는 안전하다.
- 승인 판단용 요약: 병렬화의 기대 이득은 현실적으로 4코어 1.5–2.5배, 6코어 1.7–3배, 8코어 2–3.5배(계획 단계 비중 50–80% 가정). 비용은 (a) 계획 단계의 읽기 전용화·버퍼 분리 리팩터링, (b) RNG를 계획 단계에서 쓰고 있다면 스트림 분리와 그에 따른 기존 시드 결과 변경, (c) 스레드 수 매트릭스 결정론 테스트 상시 운영, (d) 4코어·Steam Deck에서 손해가 없음을 확인하는 측정.

### Gaps
- Amdahl(1967)·Gustafson(1988) 원전과 동기화 비용(락 경합, false sharing)의 정량 자료는 인용 출처로 확보하지 않았다. 위 표는 공식에 따른 산술이다.
- 이 엔진의 실제 p(계획 단계 비중), 회사 수, 회사당 계획 비용 분포는 프로파일링 없이는 알 수 없다 — 병렬화 승인 판단의 선행 자료.
- 소비자 4–8코어 CPU의 메모리 대역폭 포화 지점에 대한 일반 수치는 찾지 않았다.
