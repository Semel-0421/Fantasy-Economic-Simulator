# 증분 계산·메모이제이션·가지치기·사전계산 (결과 보존 기법 카탈로그)

조사 기준일 2026-12-16. 대상: 단일 스레드·결정론적·턴제 경제 시뮬레이션(Rust). 목표: 결과를 바꾸지 않고 10배.
표기: **[정확]** = 결과 보존, **[근사·범위 밖]** = 결과가 달라질 수 있음.
출처 신뢰도 표기: (원문 확인) = 원문/본문을 직접 읽음, (검색 요약) = 검색 스니펫 수준이라 인용 전 원문 대조 필요.

---

## 1. 증분 / 자기조정 계산 프레임워크: 언제 이득이고 오버헤드와 보고된 속도 향상은?

### Takeaway
범용 증분 프레임워크(self-adjusting computation, Adapton, salsa, differential dataflow/DBSP)는 "작은 입력 변화 → 작은 출력 변화"일 때만 자릿수 단위 이득을 내고, 그렇지 않으면 처음부터 재계산보다 느려지는 사례가 원 논문들에 명시돼 있다. 이 엔진처럼 낭비가 몇 개의 뜨거운 루프에 집중된 경우에는 프레임워크 도입보다 그 핵심 아이디어(리비전 카운터, 조기 차단/backdating, 내구도 계층, 더티 플래그)를 손으로 옮기는 편이 근거에 부합한다.

### Cited Findings

**Self-adjusting computation (Acar 외)**
- Acar, Blelloch, Blume, Tangwongsan, "An Experimental Analysis of Self-Adjusting Computation" (PLDI 2006; 확장판 ACM TOPLAS 32, pp.1-53, 2009, DOI 10.1145/1596527.1596530). 초록: 리스트 기본 연산부터 계산기하까지, 자기조정 프로그램은 데이터의 작은 수정에 대해 처음부터 재계산보다 "orders of magnitude faster"로 반응한다. (검색 요약) — [Google Research 페이지](https://research.google/pubs/an-experimental-analysis-of-self-adjusting-computation); [Crossref 레코드](https://api.crossref.org/works/10.1145%2F1596527.1596530)
- 같은 계열 문헌의 단서: 그런 점근적 속도 향상은 드물며 "for many computations and modifications, change propagation is no faster than recomputing from scratch". (검색 요약, 어느 논문의 초록인지 원문 대조 필요) — [검색에 잡힌 관련 논문 arXiv 2105.06712](https://arxiv.org/pdf/2105.06712)
- Acar 박사논문(CMU-CS-05-129, 2005)은 의존성 추적 기법의 오버헤드가 O(1)이라고 보고. (검색 요약) — [CMU-CS-05-129](https://www.csd.cmu.edu/sites/default/files/phd-thesis/CMU-CS-05-129.pdf)

**Adapton (Hammer, Phang, Hicks, Foster, PLDI 2014, pp.156-166)**
- "Adapton: Composable, Demand-Driven Incremental Computation". 지연(lazy) 상호작용 패턴에서 전통적 증분 계산은 2×~20× 속도 향상, Adapton은 7×~2000×. mergesort에서 전통 IC는 6.5× **느려지고** Adapton은 300× 빨라짐. switching/swapping 패턴에서 전통 IC는 4×~500× **느려지는** 경우가 잦음. (검색 요약) — [논문 PDF](https://people.mpi-sws.org/~hammer/adapton-pldi2014.pdf); [UMD 프로젝트 페이지](https://www.cs.umd.edu/~mwh/papers/hammer13adapton.html)
- 아티팩트 페이지는 오버헤드를 "X from-scratch time / NonInc time", 속도 향상을 "NonInc time / X incremental time"으로 정의해 따로 보고한다(즉 처음 실행 시 비용 증가가 별도 지표). — [PLDI 2014 Artifact](https://www.cs.umd.edu/projects/PL/adapton/)
- 후속 Nominal Adapton(arXiv 1503.07792)은 기존 Adapton이 거의 항상 더 느리다고 보고하며 from-scratch 대비 최대 10900× 속도 향상을 보고. (검색 요약) — [arXiv 1503.07792](https://arxiv.org/pdf/1503.07792)

**salsa (rust-analyzer)**
- 재실행 여부 판정은 red-green 알고리즘. 쿼리 재실행 후 결과가 이전과 같으면 green으로 표시해 의존 쿼리의 재실행을 피한다. — [rustc-dev-guide: How Salsa works](https://rustc-dev-guide.rust-lang.org/salsa.html)
- Backdating: 입력이 바뀌어도 함수 출력이 동일하면 memo의 "changed at" 리비전을 이전 값으로 되돌려 하류 재계산을 막는다. — [salsa book overview (0.26.1)](https://docs.rs/crate/salsa/0.26.1/source/book/src/overview.md)
- Durability: 입력마다 변경 가능성 등급을 두고, 낮은 내구도 입력만 바뀐 리비전에서는 높은 내구도 입력에만 의존하는 쿼리의 검증을 통째로 건너뛴다. 파생 쿼리의 내구도는 직접 입력들의 최솟값. durability가 없으면 `src/lib.rs`를 조금만 바꿔도 표준 라이브러리 관련 쿼리를 전부 검증해야 하며 그 비용이 약 300 ms. — [rust-analyzer 블로그 "Durable Incrementality" (2023-07-24)](https://rust-analyzer.github.io/blog/2023/07/24/durable-incrementality.html)

**Build Systems à la Carte (Mokhov, Mitchell, Peyton Jones; ICFP 2018, PACMPL Article 79; JFP 2020 확장판)**
- 최소성(minimality) 정의: "A build system is minimal if it executes tasks at most once per build, and only if they transitively depend on inputs that changed since the previous build." 빌드 시스템을 스케줄링 × 재빌드 전략 두 축으로 분류하고 early cutoff를 변별 축의 하나로 든다. (검색 요약) — [ICFP 2018 PDF](https://www.microsoft.com/en-us/research/uploads/prod/2018/03/build-systems-a-la-carte.pdf); [JFP 2020 PDF](https://microsoft.com/en-us/research/uploads/prod/2020/04/build-systems-jfp.pdf)

**Differential dataflow / Naiad / DBSP**
- McSherry, Murray, Isaacs, Isard, "Differential Dataflow" (CIDR 2013): 전통적 증분 계산을 임의로 중첩된 반복까지 확장한 모델, Naiad 프로토타입으로 구현. 동반 발표 초록은 실데이터 워크로드에서 "orders of magnitude speedups"를 주장. (검색 요약; 배치 대비 오버헤드 수치는 확보 못 함) — [MSR 논문 페이지](https://www.microsoft.com/en-us/research/publication/differential-dataflow/)
- Budiu, Chajed, McSherry, Ryzhyk, Tannen, "DBSP: Automatic Incremental View Maintenance for Rich Query Languages", PVLDB 16(7):1601-1614, 2023 (VLDB 2023 Best Research Paper 중 하나). 스트림 계산 언어 DBSP를 정의하고 임의의 DBSP 프로그램에 대한 일반 IVM 알고리즘을 제시. 관계대수 전체·집계·재귀·스트리밍 집계를 모델링. Differential Dataflow의 더 단순한 정식화를 목표로 시작. — [PVLDB PDF](https://www.vldb.org/pvldb/vol16/p1601-budiu.pdf); [arXiv 2203.16684](https://arxiv.org/abs/2203.16684); [수상 공지](https://research.vmware.com/announcements/vrg-paper-wins-a-vldb-23-best-research-paper-award)
- McSherry, Isard, Murray, "Scalability! But at what COST?" (HotOS 2015): 발표된 여러 시스템이 잘 짠 단일 스레드 구현을 어떤 구성으로도 못 이긴다(unbounded COST). 한 출처는 RAM 기반 단일 스레드 PageRank 110 s 대 GraphLab 128코어 249 s를 인용. (검색 요약) — [USENIX 페이지](https://usenix.org/conference/hotos15/workshop-program/presentation/mcsherry); [논문 PDF 사본](https://cs.ubc.ca/~andy/538w-2016/papers/hotos15-paper-mcsherry.pdf)

**더티 플래그 (게임)**
- Robert Nystrom, *Game Programming Patterns*, "Dirty Flag". Intent: "Avoid unnecessary work by deferring it until the result is needed." 적용 조건: "The primary data has to change more often than the derived data is used." 변경 직후마다 결과가 필요하면 이득 없음. 실행 중 누계(running total) 같은 증분 갱신이 가능하면 그쪽이 재계산보다 나은 경우가 많다고 권고. (원문 확인) — [gameprogrammingpatterns.com/dirty-flag.html](https://gameprogrammingpatterns.com/dirty-flag.html)
- 같은 글의 주의점: 상태를 바꾸는 모든 경로에서 플래그를 세워야 하며 "Miss it in one place, and your program will incorrectly use stale derived data." → 변경을 좁은 API로 모을 것. 파생 데이터를 메모리에 유지해야 하므로 메모리와 속도의 교환. 세밀한 플래그는 바뀐 것만 처리하지만 부기 비용 증가, 거친 플래그는 반대. (원문 확인) — [같은 페이지](https://gameprogrammingpatterns.com/dirty-flag.html)

**Jane Street Incremental**
- 공식 페이지는 "Seven Implementations of Incremental" 강연을 self-adjusting computation 아이디어 기반 라이브러리의 역사로 소개. cutoff는 노드 재계산 시 변화가 하류로 전파할 만큼 유의한지 판정하며, 기본은 물리적 동등성 검사이고 비교 비용이 피하려는 재계산보다 싸야 한다는 설명은 비공식 코드 요약(DeepWiki) 출처. — [Jane Street tech talk](https://www.janestreet.com/tech-talks/seven-implementations-of-incremental/); [DeepWiki cutoff system (비공식)](https://deepwiki.com/janestreet/incremental/4.1-cutoff-system)

### Inferences
- 측정된 낭비(운송인 고용 8,300만 평가 중 99.3%가 용량 0, 73%가 같은 목적지 반복)는 "입력이 조금 바뀌어 재계산" 유형이 아니라 **한 번의 패스 안에서 같은 일을 반복**하는 유형이다. 이는 증분 프레임워크가 아니라 3·6절(가지치기, 루프 교환)의 대상이다. 프레임워크가 직접 맞는 곳은 턴 간 재사용(판매 계획의 직접/다중 홉 비교, 계약 체결 시 운임)이다.
- salsa에서 가져올 만한 것은 라이브러리가 아니라 세 가지 규칙이다: (a) 전역 리비전 카운터 + 값별 `changed_at`, (b) 재계산 결과가 같으면 `changed_at`을 올리지 않는 backdating(= early cutoff), (c) 입력을 내구도 계층(정적 지형/도로망 > 분기 단위 계약·운송인 > 턴 단위 재고·가격)으로 나누어 상위 계층만 의존하는 캐시는 검증조차 생략. 300 ms 사례는 "검증 자체도 비용"임을 보여 준다.
- Adapton의 6.5× 감속, 4×~500× 감속 보고와 COST 논문은 "증분화 = 무조건 이득"이 아님을 뒷받침한다. 단일 스레드에서 의존성 그래프의 노드당 부기 비용이 원래 계산(정수 연산 몇 번)보다 크면 손해다. 캐시 단위는 lot이 아니라 (출발지, 목적지, 화물 등급) 같은 굵은 키여야 한다.
- DBSP/differential dataflow는 "테이블에 대한 뷰 유지"로 표현되는 부분(화물 조회, 용량 집계)에 개념적으로 맞지만, 그 구현은 대개 손으로 쓴 `HashMap`/정렬 인덱스에 증감(delta)을 적용하는 것으로 환원된다. Nystrom의 "running total" 권고와 같은 방향이다.

### Gaps
- Acar TOPLAS 논문의 구체적 오버헤드 배수와 벤치마크별 속도 향상 표는 원문을 열지 못해 수치 미확보.
- Adapton 논문 6절의 from-scratch 오버헤드 배수 미확보.
- Differential dataflow/DBSP의 "배치 대비 증분 오버헤드" 정량 수치, DBSP(Feldera) 런타임의 Rust 임베딩 비용에 대한 신뢰할 만한 수치 미확보.
- Jane Street Incremental의 노드당 오버헤드(ns) 공식 수치 미확보. 검색에 나온 "약 250 ns/stabilization"은 제3자 프로젝트(Ripple)의 수치로, Incremental의 수치가 아님.
- GDC 발표 중 더티 플래그/캐싱을 정량적으로 다룬 1차 자료는 찾지 못함(Nystrom 책이 유일한 확인 출처).
- salsa를 시뮬레이션(컴파일러가 아닌) 워크로드에 적용한 사례 보고는 찾지 못함.

---

## 2. 턴 내·턴 간 메모이제이션: 키 설계, 무효화, 결정론 함정

### Takeaway
정확성을 지키는 메모이제이션의 핵심은 "키가 함수의 모든 입력을 덮는가"와 "무효화가 모든 변경 경로를 덮는가" 둘뿐이며, 문헌상 검증된 구현 형태는 버전/리비전 스탬프 비교(salsa)와 더티 플래그(Nystrom)이다. 결정론 함정에 대한 학술 출처는 이번 조사에서 확보하지 못했고, 아래 Inferences는 일반 공학 추론이다.

### Cited Findings
- salsa: 입력 변경마다 리비전이 올라가고, memo는 검증 시점과 `changed_at`을 보관해 의존 입력의 `changed_at`이 memo의 검증 리비전보다 새로울 때만 재실행한다. 결과가 같으면 backdating. — [rustc-dev-guide](https://rustc-dev-guide.rust-lang.org/salsa.html); [salsa book](https://docs.rs/crate/salsa/0.26.1/source/book/src/overview.md)
- salsa 기본값: 입력은 `Durability::LOW`, intern된 값은 `Durability::HIGH`. intern(= hash-consing)으로 구조적 값을 작은 ID로 바꿔 키로 쓴다. — [rust-analyzer 블로그](https://rust-analyzer.github.io/blog/2023/07/24/durable-incrementality.html)
- 더티 플래그의 정확성 조건: 변경 경로 하나라도 플래그 설정을 빠뜨리면 낡은 파생 데이터를 쓰게 된다. — [Game Programming Patterns](https://gameprogrammingpatterns.com/dirty-flag.html)
- 실제 성능 버그의 상당수가 "결과를 쓰지 않는 호출" 또는 "돌아서 가는 호출열"이며 수정은 조건 추가(건너뛰기)나 호출열 재구성이다: 109건 중 Skippable Function 34건, Uncoordinated Functions 42건; 수정 전략 Change Call Sequence 47건, Change Condition 35건. (원문 확인) — [Jin 외 PLDI 2012 PDF](https://ece.uwaterloo.ca/~wshang/soen691/current/papers/pldi118-jin.pdf)
- Clarity(Olivo, Dillig, Lin, PLDI 2015): "redundant traversal bug" = 연속 순회 사이에 수정되지 않은 자료구조를 반복 순회하는 코드로, 메모이제이션으로 재사용 가능. 약 160만 줄 Java에서 92건(미보고 72건), 오탐 5건. 수동 수리 후 입력 크기 50,000에서 모두 최소 2.45× 빨라짐. (검색 요약) — [논문 PDF](https://www.cs.utexas.edu/~lin/papers/pldi15.pdf); [PLDI 2015 페이지](https://pldi15.sigplan.org/details/pldi2015-papers/29/Automated-Detection-of-Performance-Bugs-via-Static-Analysis)

### Inferences
- **턴 내 메모**(패스 시작 시 비우는 캐시)는 무효화 문제가 없으므로 가장 안전하다. "lot별로 이미 평가한 목적지 73% 반복"은 lot 범위의 작은 방문 집합(목적지 ID 비트셋) 또는 목적지 단위 선계산으로 제거된다. 단, 평가 함수가 패스 도중 변하는 상태(남은 용량 등)를 읽는다면 그 상태의 버전을 키에 넣어야 한다.
- **계약 체결 시 양측 운임 재계산**(22,000회 12 s ≈ 호출당 0.55 ms)은 키가 (경로, 화물 속성, 요율표 버전)이라면 양측이 같은 값을 공유할 가능성이 크다. 두 번 계산하는 것은 Jin 외의 "Uncoordinated Functions" 유형에 해당한다.
- 결정론 함정(일반 공학 추론, 출처 없음): (1) 캐시 **적중 여부**가 결과에 영향을 주면 안 된다. 캐시된 함수는 순수해야 하고 RNG 소비, 로그/이벤트 발생, ID 할당 같은 부수효과가 있으면 적중 시에도 같은 순서로 재현해야 한다. (2) `HashMap` 순회 순서를 결과에 흘리지 말 것. 조회 전용으로만 쓰거나 `BTreeMap`/정렬된 `Vec`/인덱스 배열을 쓴다. (3) 부동소수점: 캐시 값과 재계산 값이 비트 단위로 같으려면 연산 순서가 같아야 한다. 증감(delta) 방식의 누계는 덧셈 순서가 달라져 f64에서 결과가 바뀔 수 있으므로 정수/고정소수점이거나 원래 순서로 재합산할 때만 [정확]. (4) 키 누락(읽는 상태를 키에 안 넣음)은 조용한 오답이므로, 디버그 빌드에서 "캐시 값 == 재계산 값"을 단언하는 섀도 검증 모드를 두는 것이 표준적 안전장치다.
- 세대 스탬프 패턴: 캐시 배열을 턴마다 지우지 않고 `stamp[i] == current_gen`일 때만 유효로 보는 방식은 지우는 비용 O(n)을 없앤다. 이번 조사에서 이 패턴만을 다룬 1차 출처는 확보하지 못했다(Gaps).

### Gaps
- 메모이제이션이 결정론적 시뮬레이션의 재현성을 깨뜨린 사례에 대한 학술·실무 1차 출처를 찾지 못함. 위 함정 목록은 추론이다.
- 세대 스탬프(generation stamp)·버전 캐시 패턴의 성능을 정량화한 출처 미확보.
- hash-consing의 비용/이득을 수치로 보고한 출처는 이번 조사 범위에서 확보 못 함.

---

## 3. 가지치기: 싼 필요조건, 상한 기반 필터, 비트셋, 지연 평가, top-k

### Takeaway
"나머지 후보의 상한이 현재 k번째 값보다 작으면 멈춘다"는 형태의 가지치기는 결과가 동일함이 증명된 계열이며(Fagin의 Threshold Algorithm, Minoux의 lazy greedy), 보고된 이득은 수 배에서 수백 배다. 다만 최악의 경우 개선 보장은 없다. 99.3%가 용량 0을 반환하는 운송인 고용 루프는 이 계열 중 가장 단순한 형태(용량>0인 행만 담은 인덱스)로 대응된다.

### Cited Findings
- Fagin, Lotem, Naor, "Optimal Aggregation Algorithms for Middleware" (PODS 2001 / JCSS 2003): Threshold Algorithm(TA)은 정렬 접근으로 마지막에 본 등급들로 임계값을 만들고, 등급이 임계값 이상인 객체 k개를 보면 정지한다. 모든 단조(monotone) 집계 함수에 대해 instance optimal(무작위 추측을 하는 알고리즘 제외). TA는 FA보다 늦게 멈추는 일이 없다. (검색 요약) — [논문 사본 (UW)](https://courses.cs.washington.edu/courses/cse591d/01sp/opt_agg.pdf); [JCSS 2003 사본](https://www.cs.ubc.ca/~laks/cpsc504/fagin-jcss03.pdf)
- NRA(No Random Access) 변형: 객체별 하한·상한 점수를 유지하고 k번째 객체의 하한이 나머지 모든 객체의 상한을 넘으면 정지. (검색 요약) — [arXiv 2202.02619 (서베이)](https://arxiv.org/pdf/2202.02619)
- TA에는 조기 정지로 근사 top-k를 내는 변형도 있다 → **[근사·범위 밖]**. — [논문 사본 (UW)](https://courses.cs.washington.edu/courses/cse591d/01sp/opt_agg.pdf)
- Lazy greedy(Minoux 1978; Leskovec 외 2007이 CELF로 대중화): 한계 이득의 낡은 상한을 우선순위 큐에 두고 맨 위만 재평가. 부분모듈성 때문에 상한이 계속 유효하므로 "the solution constructed is the same as that of" 표준 greedy. 속도 향상은 순전히 함수 평가 횟수 감소에서 나온다. (검색 요약) — [arXiv 2002.07782](https://arxiv.org/pdf/2002.07782); [arXiv 1409.7938](https://arxiv.org/pdf/1409.7938v3.pdf)
- CELF는 동일 성능으로 최대 700배 속도 향상이라고 2차 문헌이 인용(영향력 최대화 맥락). 한 적응형 greedy 연구는 4~40배 범위를 보고. 그러나 "does not guarantee an improvement on computational efficiency, i.e., in the worst case, it is as inefficient as the naive greedy algorithm". (검색 요약, 2차 출처) — [CELF++ 논문](https://www.cs.ubc.ca/~goyal/research/celf++.pdf); [arXiv 1907.13017 (리뷰)](https://arxiv.org/pdf/1907.13017)
- 성능 버그 수정의 두 번째로 흔한 전략은 조건을 추가·수정해 코드를 건너뛰는 것(Change Condition, 109건 중 35건). 109건 중 42건의 패치는 5줄 이하, 중앙값 8줄. (원문 확인) — [Jin 외 PLDI 2012](https://ece.uwaterloo.ca/~wshang/soen691/current/papers/pldi118-jin.pdf)

### Inferences
- **"용량 인덱스가 0이면 건너뛰기"**: 99.3%가 0을 반환한다면 유효 평가는 8,300만 × 0.7% ≈ 58만 건이다. 용량>0인 (경로, 목적지) 행만 담은 목록(또는 목적지별 잔여 용량 카운터 + 0이 된 행을 제외하는 비트셋)을 유지하고 그 위에서만 반복하면 평가 수가 약 140분의 1이 된다. 원래 스캔 순서를 유지한 채 0행만 빼면 선택 결과와 동점 처리 순서가 보존된다. 단, 0 반환 평가에 부수효과(통계 카운터, RNG 호출)가 없다는 전제가 필요하다.
- 가지치기가 [정확]하려면 상한이 **진짜 상한**이어야 한다(TA의 단조성, lazy greedy의 부분모듈성에 해당하는 구조적 성질). 엔진의 점수 함수(예: 순이익 = 가격 − 운임)에 대해 "운임 ≥ 직선거리 하한" 같은 성질을 증명할 수 있을 때만 쓴다. 부동소수점에서 상한 계산의 반올림이 실제 값보다 아래로 내려가면 조용히 오답이 되므로 상한에는 여유를 주거나 정수 연산을 쓴다.
- **동점 처리**가 결과 보존의 가장 흔한 함정이다. 원래 코드가 "처음 만난 최댓값"을 고르면 가지치기 버전도 `>`/`>=`와 순회 순서를 그대로 재현해야 한다. 상한이 현재 최선과 **같은** 후보는 버리면 안 되는지(원 코드가 나중 후보를 택하는 경우) 확인해야 한다.
- **전체 정렬 없는 top-k**: k개만 필요하면 크기 k 힙 또는 `select_nth_unstable`류 선택으로 O(n log k)/O(n). 결과 집합은 같지만 동점 원소의 선택과 출력 순서가 안정 정렬과 달라질 수 있으므로 (점수, 원래 인덱스) 복합 키로 전순서를 만들어야 [정확]. (출처 없는 일반 추론)
- 블룸 필터는 위음성이 없으므로 "없음" 판정으로 건너뛰는 용도라면 [정확]이다. 다만 목적지·경로 ID가 조밀한 정수라면 정확한 비트셋이 더 싸고 위양성도 없다. (출처 없는 일반 추론)
- 직접 경로 대 다중 홉 비교: 다중 홉 비용의 하한(예: 사전계산된 최단 거리 × 최소 요율)이 직접 경로 비용 이상이면 다중 홉 탐색을 생략할 수 있다. 4절의 거리표가 이 하한을 공짜로 준다.

### Gaps
- Minoux(1978), Leskovec 외(KDD 2007) 원문을 직접 확인하지 못함. "700배"는 2차 출처 인용.
- 비트셋/블룸 사전 필터의 이득을 시뮬레이션 맥락에서 정량화한 출처 미확보.
- 부동소수점 상한을 쓰는 branch-and-bound의 정확성 보장 조건에 대한 출처 미확보.

---

## 4. 거의 정적인 그래프에서의 경로·운송비 사전계산과 동적 갱신

### Takeaway
도로망 경로 탐색 연구의 최신 기법은 모두 증명 가능한 정확해를 내며, 전처리로 질의를 Dijkstra 대비 10^4~10^7배 빠르게 한다. 그러나 게임 규모(정점 수천 이하로 추정)에서는 가장 단순한 전쌍 거리표가 메모리상 가능하고 질의가 가장 빠르다. 간선이 조금만 바뀔 때는 Ramalingam-Reps 계열의 영향 범위 한정 갱신 또는 CRP식 "위상 전처리 / 가중치 커스터마이즈 분리"가 정확한 선택지다.

### Cited Findings
- Bast, Delling, Goldberg, Müller-Hannemann, Pajor, Sanders, Wagner, Werneck, "Route Planning in Transportation Networks" (Algorithm Engineering, LNCS 9220, 2016; arXiv 1504.05140, 2015-04). 서베이는 현재 최신 알고리즘이 모두 증명 가능한 정확해를 찾는다고 명시. 도로망에서는 대륙 규모에서도 "in milliseconds or less". — [arXiv 1504.05140](https://arxiv.org/abs/1504.05140); [Springer](https://link.springer.com/10.1007/978-3-319-49487-6_2)
- 서베이 Table 1 (서유럽 도로망, 이동 시간 메트릭, Intel X5680 3.33 GHz; 공간 GiB / 전처리 h:m / 질의 µs). (원문 확인, ar5iv 전반부 기준) — [ar5iv 1504.05140](https://ar5iv.labs.arxiv.org/html/1504.05140)

  | 기법 | 공간 | 전처리 | 질의 시간 |
  |---|---|---|---|
  | Dijkstra | 0.4 | – | 2,195,080 µs |
  | 양방향 Dijkstra | 0.4 | – | 1,205,660 µs |
  | CRP | 0.9 | 1:00 | 1,650 µs |
  | Arc Flags | 0.6 | 0:20 | 408 µs |
  | CH | 0.4 | 0:05 | 110 µs |
  | CHASE | 0.6 | 0:30 | 5.76 µs |
  | HLC | 1.8 | 0:50 | 2.55 µs |
  | TNR | 2.5 | 0:22 | 2.09 µs |
  | HL | 18.8 | 0:37 | 0.56 µs |
  | HL-∞ | 17.7 | 60:00 | 0.25 µs |
  | Table lookup | 1,208,358.7 | 145:30 | 0.06 µs |

- 표 조회는 대륙 규모에서 비현실적: "the table-lookup method itself is impractical, since it would require more than one petabyte of RAM"; "storing all Θ(|V|²) distances is prohibitive already for medium-sized road networks". Floyd-Warshall은 충분히 조밀한 그래프에서만 |V|번의 Dijkstra보다 빠르다. — [ar5iv 1504.05140](https://ar5iv.labs.arxiv.org/html/1504.05140)
- CRP(Customizable Route Planning): 메트릭 독립 전처리 0:12(h:m), 커스터마이즈 0.37 s. "a new cost function can be applied in roughly 370 ms"; GPU로 36 ms; 축약 기반 커스터마이즈 없이 12코어 CPU에서 약 1초. 간선 비용이 바뀌면 메트릭 의존 단계만 "partially or in full" 재실행. — [ar5iv 1504.05140](https://ar5iv.labs.arxiv.org/html/1504.05140)
- 일괄 질의: CH 버킷 기반 다대다는 "in time comparable to O(|S|+|T|) point-to-point queries in practice". PHAST(일대전체)는 순차 실행에서도 Dijkstra보다 "more than an order of magnitude faster". — [ar5iv 1504.05140](https://ar5iv.labs.arxiv.org/html/1504.05140)
- 동적 상황: ALT는 간선 비용이 변해도 원래 전처리로 "queries remain correct ... though query times may increase"(서베이 맥락상 비용이 증가만 하는 경우의 성질로 알려져 있으나 조건 문구는 원문 대조 필요). CH는 영향받은 shortcut 우회가 갱신 대비 질의가 드물 때 유용. — [ar5iv 1504.05140](https://ar5iv.labs.arxiv.org/html/1504.05140)
- Customizable Contraction Hierarchies에 대한 2025년 서베이가 존재(arXiv 2502.10519). 내용은 확인하지 못함. — [arXiv 2502.10519](https://arxiv.org/pdf/2502.10519)
- Ramalingam & Reps, "An Incremental Algorithm for a Generalization of the Shortest-Path Problem" (J. Algorithms, 1996): 양의 간선 길이에 대한 증분 SSSP. 갱신 사이의 삽입·삭제 혼합 배치를 처리. Ramalingam의 "bounded incremental computation"은 갱신 시간이 전체 그래프가 아니라 입력 변화와 출력 변화의 크기 ‖δ‖에만 의존하는 알고리즘을 뜻하며 여러 최단 경로 문제에 O(‖δ‖ log ‖δ‖)를 보고. (검색 요약) — [초록 (UW-Madison)](https://research.cs.wisc.edu/wpis/abstracts/jalg96.abs.html); [Bounded incremental computation (MSR)](https://www.microsoft.com/en-us/research/publication/bounded-incremental-computation/)
- RR 방식: 삭제(또는 가중치 증가) 시 먼저 최단 경로가 무효화된 "affected" 정점을 찾고 그 정점들만 Dijkstra식으로 재계산. KIT 논문은 RR의 동적 APSP가 최악 경우 한계는 나쁘지만 실제 그래프에서 실전 성능이 가장 좋았다고 보고. (검색 요약) — [arXiv 2508.14319](https://arxiv.org/pdf/2508.14319); [KIT 논문](https://publikationen.bibliothek.kit.edu/1000052742/3801174)

### Inferences
- 전쌍 표의 메모리는 Θ(|V|²)이므로 규모를 대입하면 된다: 거점 1,000개 → 100만 항목(4바이트면 4 MB), 5,000개 → 2,500만 항목(100 MB). 서유럽(약 1,800만 정점)에서 1.2 PB가 되는 것과 달리 게임 규모에서는 표 조회가 현실적이며 Table 1에서 가장 빠른 질의(0.06 µs급)다. 엔진의 실제 정점 수는 확인하지 못했으므로 이 판단은 규모 확인 후 확정해야 한다.
- 표 구축은 정점마다 Dijkstra(희소 그래프) 한 번씩이며 서베이가 말하듯 Floyd-Warshall은 조밀 그래프에서만 유리하다. 간선이 드물게 바뀌면 (a) 도로망 버전 카운터가 바뀔 때만 전체 재구축, (b) RR식으로 영향 정점만 갱신, (c) 분기 시작처럼 자연스러운 체크포인트에서 재구축(Nystrom의 "at checkpoints") 중 고른다. 모두 [정확].
- CH/HL/CRP는 정점 수가 수만 이상이어서 표가 메모리에 안 들어갈 때의 선택지다. 구현 복잡도가 크고, 운임이 단순 최단 거리가 아니라 화물 종류·운송인·용량 제약에 의존하면 메트릭이 여러 개가 되어 CRP의 "위상 1회 + 메트릭별 커스터마이즈" 구조가 맞는다.
- **동점 경로의 결정론**: 최단 경로가 여럿이면 사전계산 표가 원 알고리즘과 다른 경로(같은 비용, 다른 경유지)를 고를 수 있다. 비용만 쓰면 무해하지만 경유지에 따라 통행세·용량 소비가 달라지면 결과가 바뀐다. 표에는 원 탐색과 같은 tie-break로 얻은 선행자(predecessor)를 저장해야 [정확]. 부동소수점 비용은 합산 순서 차이로 동점 판정이 달라질 수 있다.
- "운송비"가 거리 × 요율 형태로 분해되면 거리표(정적, HIGH 내구도)와 요율(가변, LOW 내구도)을 분리해 캐시하는 것이 CRP의 메트릭 분리와 같은 구조다. 계약 체결 시 양측 운임 12 s는 이 분해가 가능하면 표 조회 두 번으로 줄어든다.
- 용량 제약이 있는 다중 홉(자원 제약 최단 경로)은 순수 최단 경로 전처리로 정확히 대체되지 않는다. 이 경우 거리표는 3절의 하한(가지치기)으로만 쓴다.

### Gaps
- 서베이 후반부(ar5iv 10만 자 이후: 대중교통, 다중 모드, 일부 동적 논의)는 읽지 못함. RPHAST 수치 미확보.
- ALT가 비용 변화 후에도 정확한 조건(증가만 허용)의 원문 문구 미대조.
- 수백~수천 정점 규모의 소형 그래프에서 전쌍 표 대 CH의 실측 비교 출처 미확보.
- 2016년 이후(2017~2026) 동적 최단 경로 실용 알고리즘의 최신 비교 수치는 확보 못 함. arXiv 2502.10519(CCH 서베이)는 제목만 확인.
- 엔진의 실제 그래프 규모(정점·간선 수, 변경 빈도)를 모름 → 기법 선택은 그 수치에 달려 있음.

---

## 5. lot–운송인, 구매자–판매자 배정: 운송 문제, 최소 비용 흐름, 경매 알고리즘, 동일 lot 묶음 처리

### Takeaway
경매 알고리즘·최소 비용 흐름은 **최적** 배정을 구하는 알고리즘이어서, 현재 엔진이 순차 탐욕(naive scan)으로 배정한다면 결과를 바꾼다. 따라서 "결과 보존" 목표에서는 범위 밖이며, 정확한 대안은 같은 탐욕 규칙을 인덱스/우선순위 큐로 재현하는 것과 동일한 lot을 묶어 한 번만 평가하는 것이다. 무손실 묶음은 ABM 문헌(Dynamic Agent Compression)에 선례가 있다.

### Cited Findings
- Bertsekas, "The Auction Algorithm for the Assignment Problem" (Annals of Operations Research 14, 1988, pp.105-123). 순수 형태에서 최적해를 얻으려면 ε이 충분히 작아야 하며, 정수 값일 때 ε < 1/N(N = 사람 수). 그렇지 않으면 의사다항 복잡도로 성능이 나쁠 수 있다. (검색 요약) — [논문 PDF](https://www.mit.edu/~dimitrib/TheAuctionAP.pdf)
- ε-scaling: 큰 ε에서 시작해 1/N 미만까지 줄이며 각 단계의 가격·배정을 다음 단계의 초기값으로 쓴다. 전체 복잡도 O(NA log(NC)). (검색 요약) — [LIDS 보고서 P-1653](https://dspace.mit.edu/bitstream/1721.1/2982/1/P-1653-17168586.pdf)
- 정수 연산 유지를 위해 비용을 n+1배 하면 정수 오버플로 위험. Bertsekas의 AUCTION 코드는 이 스케일링을 쓰며 비용 범위가 크면 경고. (검색 요약) — [arXiv 2205.03048](https://arxiv.org/pdf/2205.03048); [ASU 코드 노트](https://faculty.engineering.asu.edu/bertsekas/wp-content/uploads/sites/129/2020/03/Auction.pdf)
- 튜토리얼과 최신 변형: Bertsekas, "Auction Algorithms for Network Flow Problems: A Tutorial Introduction"; "New Auction Algorithms for the Assignment Problem and Extensions" (arXiv 2310.03159, 2023). — [튜토리얼 PDF](https://faculty.engineering.asu.edu/bertsekas/wp-content/uploads/sites/129/2019/10/Auction-Algorithms-for-Network-Flow-Problems-A-Tutorial-Introduction.pdf); [arXiv 2310.03159](https://arxiv.org/abs/2310.03159)
- 무손실 에이전트 묶음: JASSS의 Dynamic Agent Compression은 동일 에이전트를 개수를 가진 컨테이너로 묶으며, 무손실 모드는 엄밀히 동일하게 행동하는 에이전트만 합친다. 소수의 복잡한 에이전트만 있는 모델에는 맞지 않는다고 저자가 명시. (검색 요약) — [JASSS 10(2) 9](https://jasss.soc.surrey.ac.uk/10/2/9.html)
- 근사 묶음 **[근사·범위 밖]**: Giabbanelli & Beerman(arXiv 2409.00824, 2024)은 비슷하게 생각하는 에이전트를 커뮤니티 탐지로 대표 에이전트에 합침. 사례 연구에서 정확도가 "유지"된다고 보고하나 근사다. — [arXiv 2409.00824](https://web3.arxiv.org/abs/2409.00824)
- Lazy greedy는 표준 greedy와 같은 해를 내면서 평가 횟수만 줄인다(3절 참조). — [arXiv 2002.07782](https://arxiv.org/pdf/2002.07782)

### Inferences
- **분류가 핵심이다.** 경매/헝가리안/최소 비용 흐름/운송 문제 심플렉스는 전역 최적 배정을 구한다. 현재 엔진이 "lot 순서대로 가장 좋은 운송인을 고르고 용량을 깎는" 순차 탐욕이라면, 이 알고리즘들로 바꾸면 배정이 달라진다 → 결과 보존 목표에서는 **[결과 변경·범위 밖]**. 또 최적해가 여럿일 때 어떤 최적해가 나오는지는 구현·입찰 순서에 의존하므로 결정론 재현에도 별도 tie-break 설계가 필요하다(일반 추론).
- **탐욕의 인덱스 재현 [정확]**: 순차 탐욕은 "lot마다 후보 전체 스캔" 대신 (a) 목적지/경로별로 용량>0 운송인만 담은 정렬 구조(우선순위 큐 또는 정렬 목록 + 소진 시 제거)를 두고, (b) lot은 자기 목적지에 해당하는 구조의 맨 앞만 본다. 원 스캔과 같은 비교 키 및 같은 tie-break(원래 행 인덱스)를 쓰면 선택이 동일하다. 용량 소진은 단조(줄기만 함)이므로 lazy greedy식 "낡은 항목은 꺼낼 때 검증"이 그대로 통한다.
- **동일 lot 묶음 [정확, 조건부]**: 평가 함수의 입력이 (출발지, 상품, 품질 등급, 목적지 후보 집합 …)뿐이면 같은 키의 lot들은 같은 후보 순위를 갖는다. 130만 lot을 동치류로 묶어 류당 한 번 평가하고 수량만 순서대로 배분한다. 조건: (1) 평가가 lot 고유 ID·수량에 의존하지 않을 것, (2) 한 lot 처리 후 상태 변화(용량 감소)가 같은 류의 다음 lot 순위를 바꿀 수 있으므로 상태 버전이 바뀌면 재평가하거나 "용량이 k개 lot을 수용"하는 구간 단위로 일괄 처리할 것, (3) 원 코드의 lot 처리 순서가 류 사이에 뒤섞여 있다면 묶음 처리가 순서를 바꾸지 않는지 확인할 것. Dynamic Agent Compression의 무손실 모드가 같은 원리의 선례다.
- 운송 문제 관점에서 동일 lot을 묶으면 문제는 "공급지 × 수요지" 크기로 줄어든다(130만 행 → 류 개수 행). 최적화 알고리즘을 쓰지 않더라도 이 축소 자체는 탐욕에 그대로 적용된다.

### Gaps
- "naive scan과 동일한 결과를 내는 인덱스 기반 탐욕"을 직접 다룬 출처는 찾지 못함. 위 내용은 lazy greedy 정확성 논증과 일반 자료구조 지식에 기반한 추론이다.
- 운송 문제/최소 비용 흐름 알고리즘(네트워크 심플렉스 등)의 성능 수치는 조사하지 못함(결과 변경 기법이라 우선순위를 낮춤).
- Bertsekas 원문을 직접 열지 못해 ε 조건·복잡도는 검색 요약 수준.
- Dynamic Agent Compression의 보고된 속도 향상 수치 미확보.
- 엔진의 현재 배정 규칙(탐욕인지, 어떤 tie-break인지)을 모름 → 5절의 분류는 그 확인을 전제로 한다.

---

## 6. 알고리즘 수준의 루프 불변식 끌어올리기·루프 교환, 그리고 "우연한 이차" 패턴과 탐지법

### Takeaway
실증 연구는 성능 버그의 대부분이 입력 의존 루프 안에 있고, 수정은 대개 몇 줄짜리 "호출열 재구성" 또는 "조건 추가"이며, 기능 테스트로는 드러나지 않아 오래 숨는다고 보고한다. 탐지 도구(Toddler, Clarity)가 찾는 패턴, 즉 루프 반복 간 유사한 메모리 접근과 수정되지 않은 컬렉션의 반복 순회는 이 엔진의 측정 결과(lot마다 같은 목적지 행 재평가, 호출마다 화물 표 재스캔)와 같은 종류다.

### Cited Findings
- Jin, Song, Shi, Scherpelz, Lu, "Understanding and Detecting Real-World Performance Bugs" (PLDI 2012, pp.77-88, DOI 10.1145/2254064.2254075). Apache·Chrome·GCC·Mozilla·MySQL의 실제 성능 버그 109건 연구. (원문 확인) — [논문 PDF](https://ece.uwaterloo.ca/~wshang/soen691/current/papers/pldi118-jin.pdf)
  - 근본 원인(Table 2): Uncoordinated Functions 42, Skippable Function 34, Synchronization Issues 12, Others 23.
  - 도입 경위: Workload Issues(개발자의 워크로드 가정이 틀렸거나 낡음) 41, API Issues 31, Others 38. 다수의 버그가 "not born buggy" 즉 작성 후 워크로드 변화로 비효율이 됨.
  - 노출 조건: Always Active 15, Special Feature 75, Special Scale 71, Feature+Scale 52. "About two thirds of performance bugs need large-scale inputs to manifest in a perceivable way."
  - 수정 전략: Change Call Sequence 47, Change Condition 35, Change A Parameter 13, Others 23.
  - 패치 크기: "42 out of 109 bug patches contain five or fewer lines of code changes. The median patch size for all examined bugs is 8 lines of code." Change Call Sequence 패치 47건 중 33건은 기존 함수만 사용.
  - 위치: "over three quarters of bugs are located inside either an input-dependent loop or an input-event handler"; "About 40% of buggy code units contain a loop whose number of iterations scales with input."
  - 수명: Mozilla 성능 버그 36건은 발견까지 평균 935일, 수정까지 추가 140일. 비교군 기능 버그 36건은 발견까지 평균 252일.
  - 탐지: 109개 패치 중 50개에서 효율 규칙을 추출(검색 요약상 25개 패치의 규칙으로 MySQL·Apache·Mozilla 최신판에서 미보고 성능 문제 332건 발견, 그중 219건은 다른 애플리케이션에 규칙을 교차 적용해 발견).
- Nistor, Song, Marinov, Lu, "Toddler: Detecting Performance Problems via Similar Memory-Access Patterns" (ICSE 2013, pp.562-571). 루프 반복들이 반복적이고 부분적으로 유사한 메모리 접근 패턴을 보이는 루프를 보고한다. 그런 반복 작업은 불필요할 가능성이 높고 더 빠르게 할 수 있다는 근거. 프로파일러는 느린 코드를 찾을 수는 있어도 자동 오라클로 쓰기 어렵다는 동기. Java 9개 코드베이스에서 평가, 알려진 버그 11건을 표준 Java 프로파일러보다 높은 정확도로 탐지, 6개 프로젝트에서 새 버그 42건 발견(개발자가 10건 수정, 6건 추가 확인). (검색 요약) — [논문 PDF 사본](https://ece.uwaterloo.ca/~wshang/soen691/current/papers/icse13.pdf); [Penn State 서지](https://pure.psu.edu/en/publications/toddler-detecting-performance-problems-via-similar-memory-access-/)
- Olivo, Dillig, Lin, "Static Detection of Asymptotic Performance Bugs in Collection Traversals" (PLDI 2015, pp.369-378, DOI 10.1145/2737924.2737966). 도구 Clarity: redundant traversal bug에 대한 sound한 정적 분석. 약 160만 줄 Java에서 92건(미보고 72건), 오탐 5건. 수리 후 입력 50,000에서 모두 최소 2.45×. 임의의 점근 성능 버그 탐지는 "beyond the scope of program analysis"라 제한된 부류만 다룬다고 명시. (검색 요약) — [논문 PDF](https://www.cs.utexas.edu/~lin/papers/pldi15.pdf)
- "우연한 이차"의 전형: Sentry 엔지니어링 블로그는 흔한 패턴을 "a loop which does a linear scan on each iteration"으로 요약. 한 사례는 52,202개 클래스를 도는 루프 안의 선형 스캔으로 27억 회 이상의 연산이 발생. 흔한 수정은 해시 기반 구조로의 교체. (검색 요약, 2차 출처) — [Sentry 블로그](https://blog.sentry.io/next-halloween-im-dressing-as-on2/); [Julia Evans, "hashmaps make things fast"](https://jvns.ca/blog/2021/09/10/hashmaps-make-things-fast/)
- 더티 플래그 문헌의 관련 권고: 재계산 대신 누계를 증분 갱신할 수 있으면 그쪽이 낫다. — [Game Programming Patterns](https://gameprogrammingpatterns.com/dirty-flag.html)

### Inferences
- 측정된 네 가지 낭비를 Jin 외의 분류에 대응시키면:
  - 운송인 고용(lot × 후보 행 8,300만, 99.3%가 0): Skippable Function. 수정 전략은 Change Condition(0 용량 사전 차단) + 루프 교환.
  - 같은 lot에서 같은 목적지 73% 반복: Toddler가 찾는 "반복 간 유사 메모리 접근" 및 Clarity의 redundant traversal.
  - 계약 체결 시 양측 운임 재계산: Uncoordinated Functions. 수정 전략은 Change Call Sequence(한 번 계산해 공유).
  - 호출마다 화물 표 재스캔: 루프 안 선형 스캔 = 우연한 이차. 수정은 인덱스(해시/정렬 키) 유지.
- **루프 교환의 산술**: `for lot { for row { eval(lot, row) } }`에서 eval이 실제로는 (lot의 동치류, 목적지)에만 의존한다면 `for 목적지 { 한 번 계산 }` 후 lot은 표를 조회한다. 73% 중복 제거와 99.3% 0 용량 차단은 서로 독립적인 축이어서 곱으로 듣는다(유효 평가 ≈ 8,300만 × 0.007, 그중 목적지 중복 제거 추가). 5절의 동일 lot 묶음까지 더하면 lot 축도 줄어든다.
- Jin 외의 "중앙값 8줄", "기존 함수만으로 수정"은 10배 목표가 대규모 재설계 없이 뜨거운 루프 몇 곳의 국소 수정으로 가능할 수 있다는 정황 근거다. 다만 이는 서버·브라우저·컴파일러 대상 연구이고 시뮬레이션 엔진에 대한 직접 증거는 아니다.
- "Special Scale" 71건과 "not born buggy" 소견은 이 엔진의 상황(lot 수가 130만으로 커지며 드러남)과 부합한다. 회귀 방지에는 **입력 규모를 키워 호출 횟수를 세는 테스트**(시간 대신 평가 횟수 카운터 단언)가 적합하다. 평가 횟수는 결정론적이므로 시간 측정과 달리 흔들리지 않는다(일반 추론).
- 탐지 실무(일반 추론): (1) 함수별 호출 횟수와 "0 반환/캐시 적중 가능" 비율을 세는 계측(이미 99.3%, 73%를 얻은 방식), (2) 입력 규모를 2배로 늘려 호출 수가 4배가 되는 함수를 찾는 스케일링 실험, (3) 반복 간 인자 중복률 측정. Toddler/Clarity는 Java 대상이라 Rust에 직접 쓸 수 없다.

### Gaps
- "Accidentally Quadratic" 블로그(accidentallyquadratic.tumblr.com) 원문과 저자(Nelson Elhage로 널리 알려짐)를 이번 검색에서 직접 확인하지 못함. 위 사례는 2차 출처다.
- Rust용 알고리즘 복잡도 버그 탐지 도구(Toddler/Clarity 상당)에 대한 출처 미확보.
- Nistor 외 후속 연구(예: 조건부 탈출 누락을 찾는 CARAMEL, ICSE 2015)와 Song & Lu의 성능 버그 진단 연구는 조사하지 못함.
- 컴파일러 수준 loop-invariant code motion/loop interchange가 이런 알고리즘 수준 중복을 자동으로 제거하지 못한다는 점을 정량화한 출처 미확보(Clarity 논문의 "범위 밖" 언급이 가장 가까운 근거).
- 2017~2026년의 성능 버그 실증 연구 최신판은 검색하지 못함.
