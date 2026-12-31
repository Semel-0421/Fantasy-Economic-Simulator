# ABM / 에이전트 기반 경제 시뮬레이션의 성능·스케일링 기법 (결과 동일성 유지 전제)

표기: **[정확]** = 규칙·수치 결과를 바꾸지 않는 기법, **[조건부]** = 특정 조건(순서·난수 소비·부동소수 연산 순서 보존)을 지켜야 동일, **[비정확]** = 결과가 바뀜, **[병렬]** = 단일 스레드 범위 밖.
모든 수치는 해당 출처가 보고한 값이며 본 조사에서 재현하지 않았다.

## 1. 대규모 ABM 프레임워크가 보고하는 주 병목과 해법은 무엇인가

### Takeaway
경제 ABM에서 반복적으로 보고되는 병목은 "에이전트 수"가 아니라 (a) 시장 청산/매칭 내부의 반복 집계 루프, (b) 메시지·후보 목록의 무필터 전수 순회, (c) 이웃/상대 탐색이다. 보고된 큰 개선은 대부분 언어 교체 또는 알고리즘 교체(집계 재계산 제거, 필터링/인덱싱, 동적 가중 샘플링)에서 나왔고, 데이터 레이아웃은 그 다음이다.

### Cited Findings
- EURACE(FLAME 기반 유럽 경제 ABM) 벤치마킹 보고서: 1,688 에이전트 기본 인구에서 청산소(clearinghouse) 에이전트 함수 하나가 "전체 실행 시간의 72% 이상"을 차지. 호출 그래프상 `ClearingHouse_receive_orders_and_run` 73.5%(40회 호출) → `computeAssetPrice`/`runClearing` 72%(2,040회) → `newPrice` 71.2% → `aggregateDemand` 69.25%(**4,495,474회 호출**), `aggregateSupply` 2%. 즉 가격 탐색 반복마다 수요 집계를 처음부터 다시 계산한 것이 병목. — [Chin, Worth, Greenough, Coakley, Holcombe, Kiran, "The EURACE agent-based economic model: benchmarking, assessment and optimization", RAL-TR-2012-006, 2012](https://epubs.stfc.ac.uk/manifestation/7678/RAL-TR-2012-006.pdf)
- 같은 보고서: 청산소 알고리즘을 개선한 뒤(리비전 2723, 직렬, 240 반복, 소규모 인구, 총 6분 42초) 청산소 함수는 41.76초·10%로 내려가고, 다음 병목인 `Household stock beliefs formation`이 245.78초·61%로 1위가 됨. 저자들은 "이런 반복적 분석·최적화"를 방법론으로 제시. 개선 전 절대 시간은 본 조사에서 확인하지 못함(Gaps 참조). — [RAL-TR-2012-006](https://epubs.stfc.ac.uk/manifestation/7678/RAL-TR-2012-006.pdf)
- 같은 보고서: 병렬판에서 메시지 보드 동기화는 총 실행 시간의 5%에 불과했고, 청산소는 노드 1 CPU 시간의 35%를 차지하는 직렬 병목으로 남아 Amdahl 법칙상 병렬 가속을 제한. — [RAL-TR-2012-006](https://epubs.stfc.ac.uk/manifestation/7678/RAL-TR-2012-006.pdf)
- FLAME은 메시지 타입별로 메시지 보드를 하나씩 두고, libmboard가 에이전트별 메시지 필터링·변수 기준 정렬·이터레이터를 제공해 "에이전트가 할 일을 줄여" 성능을 개선. 초기 EURACE는 "메시지 필터링이 완성·활용되지 않아 효율이 매우 나빴다"고 보고. — [EURACE Deliverable D8.4](https://uni-bielefeld.de/fakultaeten/wirtschaftswissenschaften/lehrbereiche/etace/eurace@unibi/eurace-deliverables/EURACE.Deliverable.D8.4-(1).pdf); [EURACE Deliverable D1.4](https://uni-bielefeld.de/fakultaeten/wirtschaftswissenschaften/lehrbereiche/etace/eurace@unibi/eurace-deliverables/EURACE.Deliverable.D1.4-(1).pdf) (검색 요약 기준, 원문 수치 미확인)
- BeforeIT.jl(Poledna et al. 거시 ABM의 Julia 재구현): 오스트리아 모델 1:1000 스케일(약 8,000 에이전트) 한 스텝 기준 원본 MATLAB 대비 약 20배, MATLAB Coder 생성 C 코드 대비 4배 빠름(단일 스레드). 1:1 스케일(약 800만 에이전트)에서는 각각 43배, 12배. — [Meligrana, Devetak, Hoekstra, Reiter, Minnella, Poledna, Bardoscia, Glielmo, "BeforeIT.jl: High-Performance Agent-Based Macroeconomics Made Easy", arXiv:2502.13267, 2025](https://arxiv.org/pdf/2502.13267)
- 같은 논문의 원인 분석: "성능 개선의 가장 큰 부분은 **동적 가중 샘플링(dynamic weighted sampling)** 기법 사용으로 가능했다 … 재화 시장 교환 과정을 훨씬 효율적으로 시뮬레이션". 이 알고리즘 없이도 C 구현과 "대략 동급"이었다고 명시 → C 대비 4~12배분은 언어가 아니라 재화시장 탐색·매칭 알고리즘 교체에서 나옴. — [arXiv:2502.13267](https://arxiv.org/pdf/2502.13267)
- 같은 논문: 산업 부문별 모델 내 멀티스레딩은 코어 수 대비 준선형(sub-linear)이며, 독립 몬테카를로 실행 간 병렬화가 더 효율적. **[병렬]** — [arXiv:2502.13267](https://arxiv.org/pdf/2502.13267)
- Poledna et al. 모델의 HPC 구현: MPI+OpenMP 하이브리드로 유로존 1:1 스케일(수억 에이전트) 시뮬레이션을 목표. **[병렬]** — [Gill, Lalith, Poledna, Hori, Fujita, Ichimura, "High-Performance Computing Implementations of Agent-Based Economic Models for Realizing 1:1 Scale Simulations of Large Economies", IEEE TPDS 32(8), 2021](https://pure.iiasa.ac.at/17104)
- 기반 모델: Poledna, Miess, Hommes, Rabitsch, "Economic forecasting with an agent-based model", European Economic Review 151, 2023 — 전 부문을 포괄하고 수백만 이질적 에이전트로 구성. — [IIASA 저장소](https://pure.iiasa.ac.at/18339)
- krABMaga(Rust ABM 프레임워크): Flockers/Schelling/WolfSheepGrass/ForestFire, 1,000~128,000 에이전트, 200 스텝×10회 비교에서 Agents.jl·MASON·Mesa·NetLogo·Repast 대비 "항상 더 좋은 성능"(수치는 그림 15·16에만 있음). 저자가 꼽는 설계 요인: GC 없는 Rust, 읽기/쓰기 **더블 버퍼링**과 버퍼 스왑(`lazy_update()`; 복사하는 `update()`는 "연산 집약적"), 밀도별 필드 자료구조(저밀도 HashMap 기반 `SparseGrid2D` vs 고밀도 행렬 기반 `DenseGrid2D`), 우선순위 큐 스케줄러. — [Antelmi, Caramante, Cordasco, D'Ambrosio, De Vinco, Foglia, Postiglione, Spagnuolo, "Reliable and Efficient Agent-Based Modeling and Simulation", JASSS 27(2):4, 2024](https://www.jasss.org/27/2/4.html)
- 같은 논문: 1만 에이전트 SIR 모델 약 500만 회 보정(calibration)에서 순차 대비 8 vCPU 6.5배, 128 vCPU 92배(본문은 "96배"라 적어 표와 불일치). **[병렬]** — [JASSS 27(2):4](https://www.jasss.org/27/2/4.html)
- BioDynaMo: 최적화된 균일 격자 이웃 탐색, 공간 채움 곡선에 따른 에이전트 정렬(메모리 접근 지연 감소), 커스텀 힙 할당기, 조건 충족 시 충돌력 계산 생략 등을 결합해 Biocellion 대비 약 1자릿수, Cortex3D·NetLogo 대비 약 3자릿수 빠름, 단일 서버에서 17.2억 에이전트. (개별 기법별 기여도는 초록에 없음) — [Breitwieser, Hesam, Rademakers, Gómez Luna, Mutlu, "High-Performance and Scalable Agent-Based Simulation with BioDynaMo", PPoPP 2023, arXiv:2301.06984](https://arxiv.org/abs/2301.06984)
- BioDynaMo 논문은 "매 반복 인덱스 재구축 비용이 크다"고 지적하고, 희소 공간에서 격자를 O(#agents + #boxes)가 아닌 O(#agents)에 만드는 방법을 제시. — [arXiv:2301.06984](https://arxiv.org/pdf/2301.06984)
- FLAME GPU 계열: 고정 반경 이웃 탐색(FRNN)은 "흔히 주된 성능 제약"이며 표준 해법은 균일 공간 분할(에이전트를 조밀 배열에 저장 후 셀별 직접 접근 인덱스 생성). 추가 FRNN 최적화의 피크 가속은 1.21~1.34배 수준. **[병렬/GPU]** — [Chisholm, Maddock, Richmond, "Improved GPU near neighbours performance for multi-agent simulations", JPDC 2020](https://eprints.whiterose.ac.uk/153625/)
- FLAME GPU 2는 메시지 방식(Brute force / Spatial3D 등)을 모델러가 선택하게 하며, circles 벤치마크 저장소가 두 방식을 비교. — [Richmond et al., "FLAME GPU 2: A framework for flexible and performant agent based simulation on GPUs", Softw. Pract. Exper., 2023](https://eprints.whiterose.ac.uk/id/eprint/199416); [FLAMEGPU2-circles-benchmark](https://github.com/FLAMEGPU/FLAMEGPU2-circles-benchmark)

### Inferences
- EURACE 사례는 대상 엔진의 프로파일(후보 평가의 99%가 "용량 없음", 반복 선형 스캔, 호가창 재구축)과 구조적으로 같다. 병목은 한 함수 안의 "같은 집계를 수백만 번 재계산"이었고, 해법은 병렬화가 아니라 알고리즘 수정이었다. 수정 후 곧바로 다음 병목이 61%로 떠올랐으므로, 10배 목표는 한 번의 수정이 아니라 프로파일→수정 반복으로 접근해야 한다.
- BeforeIT의 "C와 동급 → 동적 가중 샘플링으로 추가 4~12배"는 이미 Rust인 엔진에 가장 직접적인 근거다: 컴파일 언어 수준에서도 매칭 자료구조 교체만으로 한 자릿수 이상이 남아 있다. 단, 가중 샘플링 알고리즘 교체는 난수 소비 순서를 바꾸므로 확률적 모델에서는 **[조건부/비정확]**이다(BeforeIT 자신도 확률 버전은 통계적 정합성으로만 검증 — 5번 질문 참조). 결정론적 엔진에서는 해당 없음.
- 더블 버퍼링·버퍼 스왑(krABMaga)은 "복사 대신 스왑"이라는 점에서 **[정확]**이며, 주간 턴 단위 스냅샷을 복제하는 코드가 있다면 그대로 적용된다.
- 인덱스를 매 턴 통째로 재구축하는 비용이 크다는 BioDynaMo의 지적은 호가창/입찰 큐 재구축 병목과 대응된다 → 증분 갱신 인덱스가 방향.

### Gaps
- EURACE 청산소 최적화 "전" 절대 실행 시간(표 6)을 추출하지 못해 정확한 가속 배수를 제시할 수 없다(72%→10% 비중 변화만 확인).
- EURACE D8.4/D1.4의 메시지 필터·이터레이터 벤치마크 수치는 원문을 열람하지 못했다(검색 요약만).
- krABMaga JASSS 논문의 프레임워크별 실행 시간은 그림에만 있어 수치를 얻지 못했다.
- FLAME GPU 2의 brute-force 대 spatial 메시징 가속 배수는 확인하지 못했다.
- Repast HPC, MASON(Distributed MASON), ASPEN(Sandia)의 병목 분석 문헌은 이번 조사에서 신뢰할 만한 1차 출처를 찾지 못했다.
- Gill et al. (2021)의 실행 시간·스케일링 수치는 열람하지 못했다.

## 2. 시장 청산 / 주문 매칭 / 상대 탐색을 효율화하는 기법은 무엇인가

### Takeaway
문헌에서 확인되는 방향은 (1) 가격 수준을 인덱스로 직접 접근하는 평탄 배열/비트셋 호가창, (2) 매 청산마다 전수 집계를 다시 하지 않는 증분/정렬 기반 청산, (3) 후보 집합을 재화·위치·용량 유무로 미리 좁히는 필터링이다. 자료구조 교체의 실측 가속은 1.1배~30배로 편차가 크고 플랫폼 의존적이다.

### Cited Findings
- 동일 매칭 로직에서 호가창 자료구조만 바꾼 재현 가능한 비교: 2단계 점유 비트셋을 가진 조밀 가격 배열이 Windows 호스트에서 `std::map`보다 10~50% 빠르나, Linux/glibc에서는 순위가 역전되어 `std::map`이 동급 이상. 격차의 상당 부분은 가격 수준당 트리 노드 할당/해제 비용이며 풀 할당기로 대부분 회복. **정렬된 `std::vector`는 수준 삽입/삭제가 O(L)이라 깊은 호가창에서 1.5~6배 느림.** — ["A Reproducible, Cross-Platform Study of Order-Book Data Structures in a Low-Latency Matching Engine", arXiv:2612.06326](https://arxiv.org/pdf/2612.06326) (검색 요약 기준; 저자명 미확인)
- 클라이언트 측 호가창 라이브러리 벤치마크: `std::map` 대비 수정 연산 6~20배, 조회 30배, 실제 시장 데이터에서 9~15배. — ["glass" order book 논문, arXiv:2506.13991](https://arxiv.org/abs/2506.13991v1) (검색 요약 기준)
- 실무 보고(통제되지 않은 일화): `std::map`을 틱 인덱스 평탄 벡터로 교체해 초당 80만 → 130만 주문. — [DEV Community 글](https://dev.to/c0sbyy/how-i-built-an-hft-matching-engine-and-all-the-things-i-got-wrong-e23)
- EURACE 청산소: 가격 탐색 루프가 `aggregateDemand`를 449만 회 호출해 전체의 69%를 소비 → 수요곡선을 가격 후보마다 처음부터 합산하는 구조가 원인이며 알고리즘 개선으로 10%까지 축소. — [RAL-TR-2012-006](https://epubs.stfc.ac.uk/manifestation/7678/RAL-TR-2012-006.pdf)
- BeforeIT: 재화시장의 탐색·매칭(구매자가 판매자를 가중 무작위로 선택)을 동적 가중 샘플링 자료구조로 바꾼 것이 최대 성능 요인. — [arXiv:2502.13267](https://arxiv.org/pdf/2502.13267)
- FLAME libmboard: 수신자 조건으로 메시지를 사전 필터링하고 변수 기준 정렬 순회를 제공 → 에이전트가 무관한 메시지를 읽지 않게 함. — [EURACE Deliverable D8.4](https://uni-bielefeld.de/fakultaeten/wirtschaftswissenschaften/lehrbereiche/etace/eurace@unibi/eurace-deliverables/EURACE.Deliverable.D8.4-(1).pdf) (검색 요약 기준)
- ABM 플랫폼이 기본 제공하는 공간 모델은 비용이 인지 범위에 대해 2차, 에이전트 수에 대해 선형으로 증가한다는 지적. — [IEEE Access 2020 논문 (DOAJ 레코드)](https://doaj.org/article/0388327262f94c3cb6090aa57bbc1306) (검색 요약 기준)
- JAX-LOB: GPU에서 다수 호가창을 병렬 처리해 메시지당 처리 시간 최대 75배 단축. **[병렬/GPU, 단일 스레드 목표와 무관]** — [Frey et al., "JAX-LOB: A GPU-Accelerated limit order book simulator…", arXiv:2308.13289, 2023](https://arxiv.org/abs/2308.13289v1)

### Inferences
(아래는 인용 근거에서 도출한 설계 추론이며 문헌이 대상 엔진에 대해 직접 측정한 값이 아니다.)
- **[정확] (재화, 목적지)별 역인덱스 + "용량 있음" 집합**: 로트가 모든 목적지를 평가하고 99%가 "용량 없음"이면, 용량>0인 목적지만 담는 집합(비트셋 또는 정렬된 ID 목록)을 증분 유지해 순회하면 평가 수가 약 1/100이 된다. 원래 순회 순서(예: ID 오름차순)를 그대로 보존하고, "용량 없음" 분기가 부작용(난수 소비, 로그, 카운터)을 갖지 않음을 증명해야 결과가 동일하다. FLAME의 메시지 필터링과 같은 원리.
- **[정확] 증분 집계**: 청산 중 수요/공급 누계를 가격 후보마다 재계산하지 말고, 주문을 한 번 정렬한 뒤 누적합(prefix sum)을 쓰거나 변경분만 반영. 단, 부동소수 덧셈은 결합법칙이 성립하지 않으므로 합산 순서가 바뀌면 비트 단위로 달라질 수 있다 → 정수/고정소수 회계라면 **[정확]**, f64라면 원래 합산 순서를 유지하는 경우에만 **[조건부]**.
- **[정확] 호가창을 매 턴 재구축하지 않고 유지**: 정렬 벡터의 O(L) 삽입이 깊은 책에서 1.5~6배 느리다는 결과는, 재구축(전체 재정렬)은 그보다 나쁘다는 것을 시사. 가격 수준이 이산적이고 범위가 제한적이면 평탄 배열+점유 비트셋, 아니면 B-트리/힙. 동가격 내 FIFO(또는 기존 타이브레이크) 순서를 정확히 보존해야 결과 동일.
- **[정확] 상한 기반 후보 가지치기(branch-and-bound)**: 후보의 점수 상한(예: 가격차 − 최소 운송비)이 현재 최선보다 낮으면 정밀 평가 생략. 최댓값 선택이 결정적 타이브레이크를 가지면 결과 동일. 이 기법 자체를 ABM 문헌에서 수치와 함께 다룬 출처는 찾지 못했다(Gaps).
- 플랫폼 의존성 경고(Windows vs glibc에서 순위 역전)는 native와 wasm32에서 따로 측정해야 함을 뜻한다. wasm은 할당기가 다르므로 노드 기반 트리의 할당 비용이 더 불리할 가능성이 있다(추정).

### Gaps
- "상한을 이용한 후보 가지치기"나 "지연 평가"를 경제 ABM 맥락에서 정량 평가한 논문은 찾지 못했다. 근거는 일반 알고리즘 지식 수준.
- 계약 매칭(양면 매칭, 다속성 계약)을 대규모로 가속한 ABM 문헌은 찾지 못했다.
- ASPEN/EURACE 외 거시 ABM의 재화시장 매칭 구현 비교 문헌은 미확인.
- arXiv:2612.06326, 2506.13991은 검색 요약만 확인했고 본문·저자를 직접 검증하지 않았다.

## 3. 활동/이벤트 구동 스케줄링 대 전수 폴링 — 결과를 동일하게 유지하는 조건은

### Takeaway
"비활성 구성요소를 건너뛴다"는 아이디어는 DEVS 계열의 activity tracking으로 정식화되어 있고 실행 시간 감소가 보고되지만, 범용 ABM에서 결과 완전 동일을 보장한다고 주장하는 문헌은 찾지 못했다. 정확성은 "건너뛴 구간에 상호작용이 없음을 증명할 수 있을 때만" 성립하며, 실측 가속은 교통 사례에서 1.6~2.8배로 온건하다.

### Cited Findings
- Activity tracking 패러다임: 활성 영역에만 계산을 집중. 잘 설계된 이산 사건 시뮬레이터는 상태 전이 수를 오버헤드 이상으로 줄인다. — [Muzy, Jammalamadaka, Zeigler, Nutaro, "The Activity-tracking paradigm in discrete-event modeling and simulation: The case of spatially continuous distributed systems", SIMULATION, 2011](https://www.ornl.gov/publication/activity-tracking-paradigm-discrete-event-modeling-and-simulation-case-spatially)
- 순차 시뮬레이션에서의 적용: 화재 확산 예에서 온도가 변하지 않는 셀은 비활성으로 보고 건너뜀. 비활성 모델 걸러내기는 표준 스케줄러로 충분하며 전용 엔진이 필요 없음. 다시는 활성화될 수 없는 셀(전소)은 스케줄러에서 영구 제거. — [ACTIMS 2014 논문, ITM Web of Conferences](https://www.itm-conferences.org/articles/itmconf/pdf/2014/02/itmconf_actims2014_01002.pdf)
- 화재 확산·뇌 시뮬레이션·Game of Life에서 활동 지표를 이용해 실행 시간이 감소했다고 보고(구체 배수는 요약에 없음). — [Muzy, CiSE 논문](https://niouze.i3s.unice.fr/muzy/sites/default/files/cise-muzy.pdf)
- 활동 추적 + 국소 독립 그래프(local independence graph)로 비동기 고성능 시뮬레이션. — [Mascart, Muzy, Reynaud-Bouret, arXiv:2001.01702, 2020](https://arxiv.org/abs/2001.01702v2)
- 교통 ABM의 하이브리드 "fast-forwarding": 상호작용이 배제될 수 있는 구간을 식별해 고립 차량만 이벤트 구동으로 갱신하고 나머지는 시간 구동 유지. 최대 가속 약 2.6배/1.6배(선행 연구 최대 2.8배), 고밀도에서는 기회가 거의 없음. **결과는 비트 동일이 아니라 "편차가 미미"** — 수치 적분 방식 선택으로 편차를 최소화. **[비정확에 가까움]** — [Andelfinger et al., TUM mediaTUM](https://mediatum.ub.tum.de/doc/1518530/1518530.pdf); [Andelfinger et al. 2020](https://www.tum-create.edu.sg/sites/default/files/files/andelfinger2020fidelityAIDA.pdf)
- 시간 네트워크 위 SIR: 이벤트 구동 알고리즘이 단순 구현보다 항상 빠르며, 실제 감염으로 이어지는 접촉만 처리. — ["Fast and principled simulations of the SIR model on temporal networks", arXiv:2007.14386](https://arxiv.org/pdf/2007.14386)
- 고정 시간 스텝에서 소수 에이전트만 작은 스텝이 필요하면 다수 에이전트는 대부분의 시간을 비활성으로 보낸다는 지적(건너뛰기가 유효한 조건). — [SciTePress 2018](https://www.scitepress.org/Papers/2018/69046/69046.pdf)
- 이벤트 구동은 더 유연·효율적이지만 구현이 훨씬 어렵다는 평가. — [Springer MABS 챕터](https://link.springer.com/10.1007/978-3-319-14627-0_1)
- krABMaga·Mesa 3 모두 우선순위 큐/이벤트 리스트 스케줄러를 제공. Mesa 3.0은 이벤트 스케줄링을 실험 기능으로 포함했고 3.5.1에서 `Event.__lt__`, `EventList.peek_ahead` 등의 불필요한 할당을 제거. — [JASSS 27(2):4](https://www.jasss.org/27/2/4.html); [ter Hoeven et al., "Mesa 3: Agent-based modeling with Python in 2025", JOSS 10:7668, 2025](https://joss.theoj.org/papers/10.21105/joss.07668); [Mesa v3.5.1 릴리스](https://zenodo.org/records/19032737)

### Inferences
- 주간 턴 고정 엔진에서 **[정확]**하게 쓸 수 있는 형태는 시간축을 바꾸는 이벤트 구동이 아니라 "턴 내 더티 플래그/웨이크업 목록"이다: 어떤 에이전트의 결정 입력(재고, 가격, 용량, 계약 상태)이 지난 평가 이후 변하지 않았고 결정 함수가 순수하면 이전 결과를 재사용(메모이즈)하거나 평가를 생략해도 출력이 같다. 화재 확산의 "변하지 않은 셀 건너뛰기"와 같은 논리.
- 동일성 유지를 위한 필요조건(문헌의 "상호작용이 배제될 수 있는 구간" 조건을 일반화한 추론): (1) 생략되는 평가가 난수를 소비하지 않는다, (2) 로그/통계/카운터 등 관측 가능한 부작용이 없다, (3) 남는 에이전트들의 처리 순서가 원래와 같다, (4) 입력 변화 감지가 보수적이다(거짓 "변화 없음"이 없다). 난수 스트림이 공유되면 한 번의 생략이 이후 전체 결과를 바꾼다.
- 교통 사례의 1.6~2.8배는 "비활성 비율이 낮은" 모델의 값이다. 대상 엔진처럼 평가의 99%가 무효인 경우 이론적 상한은 훨씬 높지만, 이는 문헌 수치가 아닌 추정이다.
- "영구 제거"(다시 활성화될 수 없는 개체를 스케줄러에서 삭제) 역시 **[정확]**하며, 종료된 계약·파산 기업·소진된 로트에 해당.

### Gaps
- 범용 ABM에서 활동 기반 건너뛰기가 비트 동일함을 형식적으로 증명한 문헌은 찾지 못했다.
- Muzy 2011 논문의 구체 가속 배수는 전문을 열람하지 못해 미확인.
- 증분 계산(incremental computation / self-adjusting computation)을 ABM에 적용한 문헌은 이번 조사에서 검색하지 못했다.

## 4. ABM 프레임워크 비교 벤치마크와 설계 선택에 귀속된 속도 차이

### Takeaway
공개 벤치마크는 프레임워크 간 1~2자릿수 차이를 보여주지만, 대부분 프레임워크 개발자 자신이 운영하고 버전마다 비율이 크게 흔들리며, 속도 차이의 원인을 설계 선택별로 분해해 설명하지 않는다. 가장 주목할 최신 신호는 ECS(구조체 배열) 방식 Ark.jl이 Agents.jl보다 최대 약 6배 빠르다는 점이다.

### Cited Findings
- ABMFrameworksComparison 최신 표(Agents.jl 6.2.10 = 1.0 기준 시간 비, 높을수록 느림; Ark.jl 0.5.1 / MASON 22.0 / NetLogo 6.4.0 / Mesa 3.2.0): WolfSheep-small 0.36 / 5.29 / 9.94 / 9.38, WolfSheep-large **0.17** / 7.8 / 4.81 / 3.28, Flocking-small 0.74 / 1.42 / 15.37 / 159.29, Flocking-large 0.36 / 0.61 / 19.14 / 59.5, Schelling-small 0.85 / 1.19 / 11.39 / 29.73, Schelling-large 0.99 / 1.51 / 14.33 / 26.66. — [JuliaDynamics/ABMFrameworksComparison](https://github.com/JuliaDynamics/ABMFrameworksComparison)
- 방법론: 모델별 DECLARATION.md로 사양 고정, 각 프레임워크의 문서화된 API를 "일반 사용자처럼" 사용, 시드 고정, 기본 100회 실행의 중앙값, CI에서 자동 실행. 저장소는 Agents.jl 개발자가 운영하며 속도 차이의 원인은 설명하지 않음. — [ABMFrameworksComparison](https://github.com/JuliaDynamics/ABMFrameworksComparison)
- 버전 간 변동 예: 과거 결과(Agents.jl 6.0.0, Mesa 2.1.4)에서는 WolfSheep-small이 MASON 93.0배, NetLogo 13.7배, Mesa 47.9배였고, 더 이전(Agents.jl 4.5.3, Mesa 0.8.9)에는 Mesa가 Forest Fire에서 120.5배, MASON이 Schelling에서 73.1배. — [Agents.jl 비교 문서](https://juliadynamics.github.io/Agents.jl/v5.0/comparison); [ABMFrameworksComparison](https://github.com/JuliaDynamics/ABMFrameworksComparison)
- Agents.jl v4.0 비교 페이지는 한 구현이 "시야 내 모든 이웃 대신 가장 가까운 이웃 하나만 고르는 식으로 약간 반칙"한다고 자인 → 벤치마크 구현이 모델 사양과 다를 수 있다는 경고. — [Agents.jl v4.0 비교](https://juliadynamics.github.io/Agents.jl/v4.0/comparison)
- Agents.jl 원 논문: Datseris, Vahdati, DuBois, "Agents.jl: a performant and feature-full agent-based modeling software of minimal code complexity", arXiv:2101.10072. — [arXiv](https://arxiv.org/pdf/2101.10072.pdf)
- krABMaga 자체 비교(1,000~128,000 에이전트, 4개 모델)에서 타 플랫폼보다 항상 빠르다고 보고하되, Agents.jl은 한 시나리오에서 동급이면서 "가용 메모리의 최대 90%"를 사용. 일부 플랫폼은 메모리 사용 때문에 최대 부하를 측정하지 못함. — [JASSS 27(2):4](https://www.jasss.org/27/2/4.html)
- krABMaga 팀은 ECS(Entity-Component-System) 모델의 병렬화·확장성을 두 표준 ABM 모델로 평가한 워크숍 논문도 발표. — [CEUR-WS Vol-3785 paper124](https://ceur-ws.org/Vol-3785/paper124.pdf)
- 독립 유지 저장소도 존재(규모·최신성 미확인). — [rht/abm_framework_comparisons](https://github.com/rht/abm_framework_comparisons); [krABMaga/ABM-Comparisons](https://github.com/krABMaga/ABM-Comparisons) (Rust-AB 시절 결과라고 명시)
- Mesa 3.4.1은 `select_random_empty_cell()`의 O(N) 로직을 벡터화 NumPy 연산으로 교체. — [Mesa 릴리스 노트(Zenodo)](https://zenodo.org/records/18205969)

### Inferences
- Ark.jl(아키타입 기반 ECS)이 같은 언어의 Agents.jl 대비 0.17~0.99 비율이라는 점은, 언어를 고정해도 데이터 레이아웃(컴포넌트별 연속 배열, 구조체 배열)만으로 최대 ~6배 차이가 날 수 있음을 시사한다. 다만 저장소가 원인을 분석하지 않으므로 이는 추론이다. 레이아웃 변경은 순회 순서만 보존하면 **[정확]**.
- 벤치마크 모델(WolfSheep, Flocking, Schelling)은 공간 이웃 탐색 위주라 시장·계약·회계 중심 경제 엔진의 병목과 다르다. 프레임워크 순위를 그대로 설계 근거로 쓰기 어렵고, EURACE·BeforeIT 같은 경제 모델 사례가 더 직접적이다.
- 버전 간 비율이 2~10배씩 변한다는 사실 자체가 "프레임워크 내부 구현 개선만으로 한 자릿수 변화가 흔하다"는 방증이다.

### Gaps
- 완전히 독립적인 제3자 프레임워크 벤치마크(동료심사)는 찾지 못했다.
- 설계 선택(스케줄러, 메모리 레이아웃, 공간 인덱스)별로 속도 차이를 분해한 통제 실험은 찾지 못했다.
- Rust ABM 프레임워크 간(krABMaga vs 기타) 비교나 wasm32 타깃 성능 문헌은 찾지 못했다.

## 5. 결과 동일성을 보존하는 최적화(결과 등가 리팩터링, 시뮬레이터 회귀/등가 테스트)에 관한 문헌

### Takeaway
ABM에 특화된 "비트 동일 최적화" 방법론 문헌은 찾지 못했다. 가장 가까운 실무 근거는 (a) BeforeIT의 3단 검증(단위·회계 항등식·결정론적 버전의 원본과 정확 일치), (b) 기후 모델 CESM의 비트 재현성 경험, (c) Simulink의 back-to-back 등가 테스트다. 공통 결론은 "정수/고정소수는 비트 비교, 부동소수는 연산 순서를 고정하지 않는 한 허용오차 비교"이다.

### Cited Findings
- BeforeIT.jl의 검증 계층: 함수 수준에서 특정 입력에 대해 "손으로 계산한 값과 동일"한지, 집계 수준에서 매 스텝 회계 항등식(예: GDP = 지출 합계)이 성립하는지, 모델 수준에서 "결정론적 버전이 원본 MATLAB 코드의 결정론적 버전의 세부 동작과 정확히 일치"하는지 검사. 확률적 버전은 통계 분석으로 정합성만 검증. — [arXiv:2502.13267](https://arxiv.org/pdf/2502.13267)
- CESM 기후 모델은 코드·컴파일러와 플래그·MPI 라이브러리·프로세서 수·입력이 모두 같을 때만 비트 재현적. 과학 소프트웨어나 빌드/런타임 환경의 "사소해 보이는 변경"도 부동소수 결과에 크고 예상 밖의 변화를 만들 수 있고, 컴파일러 최적화도 부동소수 결과를 바꿀 수 있음. — [Baker et al. 계열, "Keeping Science on Keel When Software Moves", CACM, 2021](https://cacm.acm.org/research/keeping-science-on-keel-when-software-moves)
- CESM Ensemble Consistency Test: 정확 일치 대신 기준 앙상블과 통계적으로 구별 가능한지 검사해 "비트 재현성을 깨지만 통계적으로 구별 불가능한 최적화"를 허용. **[비정확 허용 방식 — 본 과제 제약과 불일치]** — [CACM](https://cacm.acm.org/research/keeping-science-on-keel-when-software-moves)
- 같은 출처: 결과를 바꾼 모듈을 찾는 데 수동 이분 탐색은 확장되지 않으므로 도구가 필요. — [CACM](https://cacm.acm.org/research/keeping-science-on-keel-when-software-moves)
- Back-to-back(등가) 테스트: 모델 시뮬레이션과 생성 코드가 같은 결과를 내는지 검사. 고정소수는 비트 단위 비교가 일치하고, 부동소수는 지정 허용오차 내 비교. — [MathWorks, Back-to-Back Equivalence Testing](https://www.mathworks.com/help/sltest/ug/back-to-back-equivalence-testing.html); [MathWorks, Numerical Consistency](https://au.mathworks.com/help/rtw/ug/numerical-consistency-of-model-and-generated-code-simulation-results.html)
- krABMaga 논문은 "신뢰성"을 Safe Rust 준수로 정의(메모리 안전)하며, 결과 등가성 테스트 방법은 다루지 않음. — [JASSS 27(2):4](https://www.jasss.org/27/2/4.html)

### Inferences
- 대상 엔진에 대한 등가 검증 설계(위 근거의 조합, 추론): 구 구현을 참조 오라클로 유지하고 신 구현과 같은 시드로 나란히 실행해 매 턴 전체 상태의 해시(또는 직렬화 바이트)를 비교하는 back-to-back 테스트 + 매 턴 회계 항등식 검사(BeforeIT 방식). 최초 불일치 턴을 자동으로 좁히는 이분 탐색 도구를 갖추면 CESM이 지적한 "수동 이분의 비확장성"을 피한다.
- native와 wasm32는 컴파일러·수학 라이브러리가 다르므로 CESM 경험상 f64 연산이 있으면 타깃 간 비트 동일을 가정할 수 없다. 최적화 전후 비교는 같은 타깃끼리 수행해야 하며, 회계가 정수/고정소수이면 이 위험이 사라진다.
- 최적화가 결과를 바꾸는 전형적 경로(위 문헌과 일반 원리에서 도출): 부동소수 합산 순서 변경, 해시맵 순회 순서 의존, 난수 소비 횟수/순서 변경, 동률 타이브레이크 변경, 정렬의 안정성 차이. 각 최적화마다 이 다섯 가지를 체크리스트로 점검하면 된다.

### Gaps
- ABM/경제 시뮬레이터의 결과 등가 리팩터링을 직접 다룬 동료심사 논문은 찾지 못했다(검색 1회, JASSS·WSC·TOMACS에서 해당 주제의 히트 없음).
- 시뮬레이터 대상 differential testing / metamorphic testing 문헌은 이번 조사에서 확보하지 못했다.
- 결정론적 시뮬레이션의 상태 해시 비교(게임 업계의 lockstep desync 탐지 등)에 관한 학술 출처는 조사 범위에 넣지 못했다.
