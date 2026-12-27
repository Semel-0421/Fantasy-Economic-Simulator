# 헥스 샛길 구현 계획

영어 원본: 2026-12-22-hex-trails.md (구현 담당은 영어 원본을 따릅니다)

> **에이전트 작업자용:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용해 이 계획을 작업 하나씩 구현합니다. 단계는 진행 상황을 추적하기 위해 체크박스(`- [ ]`) 문법을 씁니다.

**목표:** 헥스 지도에서 땅이 서로 맞닿은 장소들 사이에 샛길이 생깁니다. 샛길은 뒷길입니다. 지나는 타일에 따라 비용이 듭니다. 관세를 내지 않고 허가도 필요 없습니다. 모든 길 종류 중 가장 위험하며 보험을 들 수 없습니다.

**구조:** 타일 지도가 데이터(`map_tiles.csv`)가 되고, `fes-data`가 이를 `MapDef`로 읽어 들입니다. `build_routes`가 정수 계산만으로 타일에서 샛길을 계산합니다. 그리고 새 지형 종류 `Trail`의 길로 `RouteTable`에 덧붙입니다. 그래서 길을 쓰는 모든 기능이 샛길을 보게 됩니다. 뒷길 규칙은 관세를 매기고, 허가를 확인하고, 보험을 파는 곳에 넣는 작은 지형 검사입니다.

**기술 구성:** Rust 작업공간 `engine/`(fes-core, fes-data, fes-sim), nextest, 속성 테스트에는 프로젝트 자체의 시드 기반 난수 생성기를 씁니다(새 의존성 없음). 타일 도구용 Node 스크립트 하나가 있으며 엔진 빌드 밖에 있습니다.

**설계서:** `Docs/superpowers/specs/2026-12-22-hex-trails-design.md`(2026-12-22 사용자 승인). 어떤 작업이든 시작하기 전에 전체를 읽습니다.

## 전체 공통 제약

- 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽습니다. 커밋은 경로를 명시해서 합니다(`git commit -- <paths>`). `git add -A`는 절대 쓰지 않습니다. 푸시하지 않습니다.
- 테스트를 돌리는 곳: `D:/FES-work/briefs/test-place-order.md`. PC에서는 `cargo fmt --all --check`, `cargo check`, 그리고 이 계획에서 새로 만들거나 바꾼 테스트만 돌립니다. 빌드 잠금 `D:/FES-work/build.lock` 아래에서 `--lib` 또는 `--test integration`과 `-j 4`를 붙여 돌립니다. Clippy, 인접 테스트 묶음, 기본 테스트 묶음은 검토 후 클라우드에서 돌립니다. 벤치마크와 10년·30년 실행은 하지 않습니다.
- 샛길 계산에는 정수 계산만 씁니다. 모든 곳의 순서는 고정합니다. 시뮬레이션에 새 난수 추첨을 넣지 않고 기존 추첨의 위치를 옮기지 않습니다.
- `map_tiles.csv`가 없는 데이터 세트는 이 계획 이전과 똑같이 동작합니다(길 개수와 id가 같습니다).
- 설계서 표의 모든 숫자는 설정 기본값인 임시값입니다. 코드에 상수로 박지 않습니다.
- 기록해 둔 해시나 기록해 둔 숫자는 통과 조건이 아닙니다(사용자, 2026-12-08과 2026-12-22). 값이 바뀌는 고정 데이터(fixture)는 여기서 다시 기록하지 않고 보고서의 `FOR THE CLOUD` 항목에 적습니다.
- 파일 크기는 저장소의 공개된 크기 제한(리팩터링 기준) 안에 둡니다. 제한을 넘기지 말고 파일을 나눕니다.
- 선행 조건(설계서 8절): 종자 수정과 상인 수요 수정이 `claude/plan4a-impl`에 합쳐진 뒤에만 시작합니다. 그 최신 지점에서 브랜치를 만듭니다.
- 작업 1부터 `data/free`와 `data/fullscale`에는 타일 파일이 있습니다. 작업 4부터 그 세계에는 샛길이 생깁니다. 이 데이터 세트에서 길 개수, 해시, 상인의 결과를 고정해 둔 기존 테스트는 실패할 수 있습니다. 길 개수나 데이터·설정 해시를 고정한 테스트가 여러분이 돌리는 파일 안에 있으면, 그것을 깨뜨리는 작업에서 고칩니다. 그 밖의 예상 실패는 모두 이유와 함께 `FOR THE CLOUD`에 적습니다. 규칙을 검사하는 테스트는 절대 느슨하게 만들지 않습니다.
- 각 작업은 `.superpowers/sdd/hex-trails/report.md`의 보고서 한 절로 끝냅니다. 내용은 바뀐 것, 출력이 포함된 테스트, 스스로 내린 결정과 그 이유, 확인하지 않은 것입니다.

## 검토 때 집중해서 볼 것

1. 노드 구성이 `map_nodes.csv`와 다른 타일 파일(타일이 없는 도시, 알 수 없는 노드를 가리키는 타일, 물 타일 위의 노드): 불러올 때 분명한 오류를 내고 거부하며 아무것도 만들지 않습니다. 작업 1에서 테스트합니다.
2. 두 장소를 잇는 육로가 제3의 장소 타일을 지나거나 동서 연결(지도 양끝이 이어지는 부분)을 넘는 길뿐인 경우: 샛길이 있고 그 경로는 가장 싼 경로입니다. 작업 3에서 테스트합니다.
3. 선사시대가 끝나기 전에 저장하고 다시 불러온 게임: `restore_roads`가 다시 만든 길 표에는 같은 id의 같은 샛길이 있습니다. 작업 4에서 테스트합니다.
4. 한 나라에서 산 상품을 허가 없는 무리가 샛길로 다른 나라에 옮기고, 그다음 도로로 더 옮기는 경우: 관세는 샛길 구간에서만 빠지고 도로 구간에서는 부과됩니다. 작업 5에서 테스트합니다.
5. 플레이어가 샛길 이동 중에 게임을 저장하고 불러온 경우: 같은 턴에 같은 비용으로 도착합니다. 작업 5에서 테스트합니다.

---

### 작업 0: 타일 도구와 타일 파일 두 개

**파일:**
- 생성: `Tools/map-tiles/export_tiles.mjs`, `Tools/map-tiles/README.md`
- 생성: `data/free/map_tiles.csv`, `data/fullscale/map_tiles.csv`

**인터페이스:**
- 만드는 것: `map_tiles.csv`. 첫 줄은 `# cols=<n> rows=<n> wrap=1 seed=free-1`입니다. 그다음 머리글 `q,r,terrain,river,node`가 오고, 격자의 타일마다 한 줄씩 `r`, 그다음 `q` 순으로 정렬합니다. `terrain`은 `plains, pasture, forest, hills, mountain, coast, water` 중 하나입니다. `river`는 `1`이거나 빈칸입니다. `node`는 `map_nodes.csv`의 키이거나 빈칸입니다.

- [ ] **1단계:** `export_tiles.mjs`를 작성합니다. 인자로 받은 데이터 폴더의 `map_nodes.csv`와 `map_routes.csv`를 읽습니다. 생성기의 입력은 노드를 엔진의 노드 순서로 늘어놓아 만듭니다(`engine/fes-sim/src/world/nodes.rs:260-264`: 레벨, 그다음 상위 노드 번호, 그다음 키. CSV의 줄 순서가 아닙니다). 기존 생성기를 외부에 공개된 진입점 `layoutHexMap`(`web/src/map/hex_layout.ts`. 같은 코드가 `origin/codex/v44-m2-cloud`의 `Tools/v44/native/mapgen/`에 있습니다)으로 seed `free-1`을 주어 실행하고, 위의 파일을 씁니다. 도로 표시는 쓰지 않습니다. 생성기는 TypeScript이고 import에 확장자가 없으며 `layout.ts`가 `../i18n`을 가져오므로 순수 Node로는 실행할 수 없습니다. `web/`에서 `npm ci`를 실행하고, Vite가 이미 가져오는 esbuild로 진입점을 묶습니다(묶을 때 필요하면 i18n import는 빈 대체물로 바꿉니다). `web/package.json`에 의존성을 추가하지 않습니다. 파일에는 노드 id를 쓰지 않고 키만 씁니다. 따라서 순서는 생성기가 무엇을 어디에 놓는지에만 영향을 줍니다.
- [ ] **2단계:** `data/free`와 `data/fullscale`에 대해 실행합니다. 각각 두 번 실행해 비교합니다. 두 출력은 바이트까지 같아야 합니다.
- [ ] **3단계:** 두 지도의 크기 보고를 보고서 파일에 적습니다. 격자 크기, 육지 타일 수, 지형별 타일 수, 타일이 있는 장소 수를 적습니다. 그리고 (일회용 스크립트로, 헥스 거리만 사용해) 각 마을에서 자기 도시까지의 거리와 가장 가까운 다른 장소까지의 거리를 최소, 중앙값, 최대로 적습니다.
- [ ] **4단계:** 도구, README(실행 방법, 다시 실행해야 하는 때), 파일 두 개를 커밋합니다.

생성기를 클라이언트 밖에서 실행할 수 없으면 `BLOCKED`와 무엇이 부족한지를 적고 멈춥니다.

### 작업 1: 타일 파일 불러오기와 검사

**파일:**
- 생성: `engine/fes-data/src/tiles.rs`
- 수정: `engine/fes-data/src/map.rs`(`MapDef`), `engine/fes-data/src/lib.rs`
- 테스트: `engine/fes-data/tests/tiles.rs`

**인터페이스:**
- 만드는 것:
  ```rust
  pub const MAP_TILES_FILE: &str = "map_tiles.csv"; // in tiles.rs; presence is asked with `DataSource::exists` (source.rs:8)
  #[repr(u8)] pub enum TileTerrain { Plains = 0, Pasture = 1, Forest = 2, Hills = 3, Mountain = 4, Coast = 5, Water = 6 }
  pub struct TileMap {
      pub cols: i32, pub rows: i32, pub wrap: bool,
      pub terrain: Vec<TileTerrain>,   // index = r * cols + q_column
      pub river: Vec<bool>,
      pub node_key: Vec<Option<String>>, // per tile
  }
  impl TileMap {
      pub fn index(&self, q: i32, r: i32) -> Option<usize>;
      pub fn neighbours(&self, tile: usize) -> impl Iterator<Item = usize>; // six, with the wrap, inside the grid
  }
  // MapDef gains:
  pub tiles: Option<TileMap>,
  ```
  축 좌표 `q`를 열(column)로 바꾸는 방식은 생성기의 격자(`gen/grid.ts`, 뾰족한 쪽이 위)를 따릅니다. 예시 하나를 풀어 쓴 문서 주석으로 적어 둡니다.

- [ ] **1단계: 실패하는 테스트**를 `tests/tiles.rs`에 작성합니다. 각 테스트는 작은 메모리 안 데이터 원본을 씁니다.
  - `a_good_file_loads`: 3 x 2 격자, 노드 두 개. `cols == 3`, `rows == 2`이고 지형과 노드 키는 적힌 그대로입니다.
  - `no_file_means_no_tiles`: `MapDef::load`가 `tiles == None`을 줍니다.
  - 거부 사유마다 테스트 하나씩, `Err(DataError::Format(_))`와 해당 줄을 알려주는 메시지를 확인합니다. 사유: 알 수 없는 지형, 알 수 없는 노드 키, 노드 키 중복, 타일이 없는 도시나 마을, `water` 타일 위의 노드, 격자 밖의 타일, 같은 좌표 중복, 없거나 잘못된 첫 줄, `cols * rows`보다 적은 타일.
  - `the_tile_file_is_part_of_the_data_hash`: 지형 하나가 바뀌면 `MapDef::compute_hash`가 달라지고, `tiles`가 `None`이면 타일 없는 해시와 같습니다.
  - `neighbours_wrap_east_west`: 4 x 3 격자에서 0열의 타일은 3열에 이웃이 있고, 0행 위에는 이웃이 없습니다.
- [ ] **2단계:** `cargo nextest run -p fes-data --all-features --test tiles -j 4`를 실행합니다. 테스트가 컴파일에 실패하거나 실패해야 합니다.
- [ ] **3단계:** `tiles.rs`와 `MapDef` 필드를 구현합니다. `MapDef::load`는 원본에 파일이 있으면 읽습니다.
- [ ] **4단계:** 같은 명령을 실행해 모두 통과하는지 확인합니다. 그다음 테스트 `shipped_tile_files_load` 하나를 더 만들어 실제 배포하는 두 데이터 세트를 불러옵니다.
- [ ] **5단계:** 커밋합니다.

### 작업 2: 다섯 번째 지형과 샛길 설정

**파일:**
- 수정: `engine/fes-core/src/enums.rs:41`(`RouteTerrain { Road = 0, Mountain = 1, River = 2, Sea = 3, Trail = 4 }`), `engine/fes-data/src/config/reader.rs:14`(`TERRAINS`), `engine/fes-data/src/config/fields.rs:228-230`과 `defaults.rs:273-285`(크기 4 배열이 5가 됩니다), `engine/fes-data/src/config/tiers_and_terrain.rs`, `engine/fes-data/tests/config.rs:44`가 읽는 설정 고정 데이터 `config_fields.json`, `engine/fes-data/src/map.rs`(길 읽기)
- 생성: `engine/fes-data/src/config/trail.rs`
- 테스트: `engine/fes-data/tests/config_trail.rs`

**인터페이스:**
- `SimulationConfig`에 만드는 것:
  ```rust
  pub trail_tile_time_permille: [i32; 7], // by TileTerrain; default [250, 250, 400, 500, 1000, 250, 0]
  pub trail_tile_charge: [i32; 7],        // default [1, 1, 2, 2, 4, 1, 0]
  pub trail_river_time_permille: i32,     // 250
  pub trail_max_turns: i32,               // 3
  pub trail_max_per_place: i32,           // 4
  pub trail_min_cost_per_unit_permille: i32, // 1500
  ```
  설정 키는 `trail.time.<terrain>`, `trail.charge.<terrain>`, `trail.river_time`, `trail.max_turns`, `trail.max_per_place`, `trail.min_cost_per_unit`입니다. 물에는 키가 없습니다. 지나갈 수 없기 때문입니다. 지형 배열의 샛길 항목은 추가 턴 0, 비용 배수 1.0, 위험도는 Mountain 기본값의 두 배입니다.
- 범위 검사: 지나갈 수 있는 지형의 시간과 비용은 1 이상, `max_turns`는 1..=8, `max_per_place`는 0..=12(0이면 샛길이 꺼집니다), 최저 비용 permille(천분율)은 0 이상입니다.

- [ ] **1단계: 실패하는 테스트:** `defaults_match_the_spec`(위의 값들), `keys_override_defaults`, 범위 검사마다 거부 테스트 하나씩, 기본값에서 `trail_danger_is_above_every_other_terrain`, `map_routes_refuses_trail_as_a_terrain`(지형이 `Trail`인 `map_routes.csv` 줄은 `DataError::Format`을 냅니다).
- [ ] **2단계:** `cargo nextest run -p fes-data --all-features --test config_trail -j 4`를 실행해 실패를 확인합니다.
- [ ] **3단계:** 구현합니다. `cargo check --workspace --all-features --tests`가 깨끗해야 합니다. 작업공간 안의 `RouteTerrain`에 대한 모든 `match`와 모든 `[_; 4]` 지형 배열은 컴파일러나 `grep -rn "terrain_danger\|terrain_extra_turns\|terrain_cost_multiplier\|RouteTerrain::" engine`으로 찾습니다. 각 위치를 보고서에 적고, 이제 Trail에 대해 무엇을 하는지 적습니다. Trail의 `is_water`는 false를 유지합니다.
- [ ] **4단계:** 테스트 파일과 기존 `-p fes-data --test config`를 실행합니다. 새 키는 설정 해시와 실제 적용 값을 바꿉니다. 그래서 `hash_matches_csharp`, `effective_values` / `missing_key` 테스트(`tests/config.rs:35-70`), `config/parity.rs`가 영향을 받습니다. C#과의 일치는 더 이상 목표가 아닙니다(기준 해시 검사는 중지 상태). 따라서 새 키에 맞춰 기록된 고정 데이터 값을 갱신하고 보고서에 그렇게 적습니다. 테스트를 삭제하지 않습니다. `database.rs:88`과 `:299`의 데이터 해시도 바뀝니다. 이를 고정한 테스트를 적습니다.
- [ ] **5단계:** 커밋합니다.

### 작업 3: 샛길 계산

**파일:**
- 생성: `engine/fes-sim/src/world/trails.rs`, `engine/fes-sim/src/world/trails/tests.rs`
- 수정: `engine/fes-sim/src/world/mod.rs`(모듈 선언 줄)

**인터페이스:**
- 사용하는 것: `TileMap`, 샛길 설정, `NodeTable`(레벨, 대륙, 키로 찾는 번호).
- 만드는 것:
  ```rust
  pub struct Trail { pub a: i32, pub b: i32, pub travel_turns: i32, pub cost_per_unit: i32, pub tiles: Vec<u32> } // a < b, tiles from a's tile to b's tile
  /// `direct` answers "is there a route of the map data between these two nodes, either way".
  /// `cheapest_road` is the Road-terrain route of the map data with the lowest cost per turn, as `(cost_per_unit, travel_turns)`; None when there is none.
  pub fn compute_trails(tiles: &TileMap, nodes: &NodeTable, config: &SimulationConfig,
      direct: &dyn Fn(i32, i32) -> bool, cheapest_road: Option<(i32, i32)>) -> Vec<Trail>; // sorted by (a, b)
  ```
- 규칙은 모두 설계서 5.2부터 5.4까지에서 왔습니다. 한 걸음의 비용은 두 타일의 평균입니다(2배 단위로 계산합니다). 강에 의한 시간은 타일 값에 먼저 더합니다. 순서는 (시간, 비용, 낮은 노드 번호)입니다. 장소의 땅은 여러 출발점에서 동시에 하는 탐색 한 번으로 정합니다. 이웃은 땅이 맞닿은 장소들입니다. 경로는 두 노드 타일 사이를 지나갈 수 있는 타일로 잇는 진짜 가장 싼 경로입니다(제3의 장소 땅을 지날 수 있습니다). 그다음 설계서의 순서대로 제한을 적용합니다. 직접 잇는 길이 없을 것, 같은 대륙일 것, `max_turns`, 그리고 각 끝이 (턴, 비용, 상대 노드 번호) 순으로 가장 싼 `max_per_place`개를 고르며 양쪽 끝 모두의 목록에 있어야 합니다. `travel_turns = max(1, ceil(time / 1000))`입니다. `cost_per_unit = max(ceil(charge), ceil(floor_permille * road_cost * turns / (1000 * road_turns)))`이며, i64로 한 번만 나누고 한 번만 올림합니다. Road 길이 없으면 최저 비용은 0입니다.

- [ ] **1단계: 실패하는 테스트**를 `trails/tests.rs`에 작성합니다. 손으로 만든 타일 지도를 씁니다(보조 함수 `grid(rows: &[&str])`: 글자는 지형이고 숫자는 장소를 표시합니다).
  - `two_villages_on_plains_three_tiles_apart`: 250짜리 걸음 세 번이면 시간 750, 따라서 1턴입니다. 비용은 3입니다(최저 비용 2보다 크므로 3). `tiles.len() == 4`.
  - `water_is_never_crossed`: 두 장소 사이의 호수 때문에 더 긴 물가 경로를 써야 합니다. 물가 경로가 없으면 샛길도 없습니다.
  - `mountain_costs_more_than_going_round`와 `the_wrap_joins_east_and_west`.
  - `no_trail_where_a_direct_route_exists`, `no_trail_across_continents`, `no_trail_longer_than_max_turns`.
  - `each_place_keeps_its_cheapest_and_both_ends_must_agree`: 이웃이 여섯인 중심지와 `max_per_place = 4`.
  - `region_nodes_are_not_trail_ends`.
  - `the_floor_makes_a_trail_dearer_than_the_cheapest_road`, 설계서의 숫자를 씁니다. 도로 비용이 턴당 1, 최저 비용 1500이면 1턴은 최소 2, 2턴은 최소 3입니다.
  - 검토 집중 2: `the_path_may_cross_a_third_places_tile`.
  - `the_land_of_a_place_is_connected`(아래 속성 테스트 묶음에도 넣습니다).
  - 속성 테스트: 엔진의 시드 기반 난수 생성기로 만든 최대 8 x 6 타일의 무작위 지도 200개. `a_trail_equals_the_brute_force_cheapest_path`(정답 확인용으로 쌍마다 단순 Dijkstra), `trails_are_the_same_on_a_second_run`, `no_place_exceeds_the_cap`, `every_tile_of_a_path_is_passable_and_adjacent_to_the_next`.
- [ ] **2단계:** `cargo nextest run -p fes-sim --lib --all-features -j 4 -E 'test(/world::trails::/)'`를 실행해 실패를 확인합니다.
- [ ] **3단계:** `compute_trails`를 구현합니다.
- [ ] **4단계:** 다시 실행해 통과를 확인합니다. `shipped_maps_give_trails`(두 데이터 세트 모두 샛길이 하나 이상 있고 제한을 어기는 것이 없음)를 추가합니다. 두 지도에 대해 보고합니다. 샛길 수, 장소당 나가는 길 수의 전후(평균, 최대), 타일 단위 샛길 길이(최소, 중앙값, 최대), `compute_trails`에 걸린 시간.
- [ ] **5단계:** 커밋합니다.

### 작업 4: 길 표에 샛길 넣기

**파일:**
- 수정: `engine/fes-sim/src/world/routes.rs`(`build_routes`), `engine/fes-sim/src/world/mod.rs:674`(`TrailPaths` 등록), `engine/fes-sim/src/agents/start/history.rs:109-128`(`restore_roads`), `engine/fes-sim/src/agents/start/history/effects.rs:31-39`(`NewRoad` 후보), `engine/fes-sim/src/agents/start/history/planning.rs:20`, `engine/fes-sim/src/commands/places.rs:280-345`(`BuildRoad`), `engine/fes-sim/src/agents/state_projects.rs`(고속도로와 도로 건설 위치, 약 385-411), `engine/fes-sim/src/agents/defense.rs:155`, `engine/fes-sim/src/views/trip_quote.rs:54`, `engine/fes-golden/src/record_data.rs:89`(호출하는 곳)
- 테스트: `engine/fes-sim/tests/trails_routes.rs`(`tests/main.rs`에 추가)

**인터페이스:**
- 사용하는 것: `compute_trails`(작업 3).
- 만드는 것:
  ```rust
  pub struct TrailPaths { pub first_route: usize, pub tiles: Vec<Vec<u32>> } // tiles[k] belongs to routes first_route + 2k (a->b) and first_route + 2k + 1 (b->a, same tiles reversed when read)
  impl RouteTable { pub fn is_trail(&self, route: usize) -> bool }
  pub fn build_routes(map: &MapDef, nodes: &NodeTable, config: &SimulationConfig) -> Result<(RouteTable, TrailPaths), SimError>
  ```
  지도 데이터의 길은 id가 그대로입니다. 샛길은 그 뒤에 `compute_trails`의 순서로 붙습니다. 각 샛길은 방향이 있는 길 두 개이며, 지형은 `Trail`, `base_fee`는 0이고, 지형 배열의 Trail 항목을 다른 지형과 똑같이 적용합니다.

- [ ] **1단계: 실패하는 테스트**를 작은 메모리 안 지도(각각 타일이 있는 도시와 마을 몇 개, 테스트 보조 `tests/common/trails.rs`로 만듭니다)와 `data/free` 자체에서 작성합니다.
  - `data_routes_keep_their_ids_and_trails_follow`.
  - `both_directions_exist_with_equal_turns_and_charge`.
  - `a_data_set_without_tiles_has_no_trail_and_the_old_route_count`.
  - `road_distances_reach_over_a_trail`: 서로 다른 도시에 속한 두 마을 사이의 `RoadDistances::turns`가 샛길의 턴 수입니다.
  - `new_road_never_picks_a_trail`, `build_road_on_a_trail_is_refused`(명령의 `RejectCode`), `state_road_sites_and_defence_skip_trails`, `history_region_adjacency_ignores_trails`(`data/free` seed 1에서 타일 파일이 있을 때와 없을 때 사건 배치 목록이 같습니다).
  - `trip_quote_view_works_on_a_trail`(panic이 없고 `base_weeks`가 샛길의 턴 수와 같습니다).
  - 검토 집중 3: `restore_roads_rebuilds_the_same_trails`: 선사시대 중이나 생성 직후에 저장하고 불러와서 `RouteTable`과 `TrailPaths` 전체를 비교합니다.
  - `road_state_covers_trail_routes_with_defaults`: 포장 없음, 소유자 없음. `RoadState`를 저장하고 불러오면 그대로입니다.
- [ ] **2단계:** `cargo nextest run -p fes-sim --test integration --all-features -j 4 -E 'test(/trails_routes::/)'`를 실행해 실패를 확인합니다.
- [ ] **3단계:** 구현합니다. `build_routes`를 호출하는 모든 곳은 두 값의 쌍을 받습니다. 여행 견적 화면 데이터(view)는 샛길의 턴 수를 `RouteTable`에서 읽습니다(지도 데이터에는 샛길 항목이 없습니다).
- [ ] **4단계:** 다시 실행해 통과를 확인합니다. 호출하는 쪽이 바뀌었으므로 기존 `road_distance`, `world_module`, `wait_on_road` 테스트 파일도 한 번 실행합니다.
- [ ] **5단계:** 커밋합니다.

### 작업 5: 뒷길 규칙

**파일:**
- 수정: `engine/fes-sim/src/commands/travel.rs`(163의 `quote`: 관세, 특산품 추가 요금, 보험. 약 322-335의 `trade_license_needed` / `cargo_may_leave`. 보험 선택), `engine/fes-sim/src/agents/merchants/job_coins.rs:421`(`may_go`), 그리고 길을 따라 이동할 때 관세를 매기거나 허가 항목을 확인하는 모든 곳: `agents/merchants/job.rs`, `job_trip.rs:123`(`trip_charges`), `flow_job.rs`, `flow_requests.rs`, `aggregate.rs`, `system.rs`, `agents/intermediation/carriage/quote.rs`, `world/extras.rs`
- 테스트: `engine/fes-sim/tests/trails_back_way.rs`(`tests/main.rs`에 추가)

**인터페이스:**
- 사용하는 것: `RouteTable::is_trail`.
- 만드는 것: 새 공개 타입은 없습니다. 반복을 없애는 곳에 보조 함수 하나를 둡니다. `pub fn arrival_levies_apply(routes: &RouteTable, route: usize) -> bool`(샛길이면 false)이며, 모든 관세 위치에서 씁니다.
- 여기서 정한 것: `trade_license_needed`, `cargo_may_leave(ctx, from, to)`, `may_go`는 함수 형태를 그대로 두고 `find_route`로 길을 찾습니다(샛길은 도로와 겹치지 않으므로 순서 있는 장소 쌍마다 길은 하나입니다). 나라 간 무역 허가만 바뀝니다(`may_go`, `cargo_may_leave`). `job.rs:816`, `flow_job.rs:787`, `flow_requests.rs:273`의 `license_row` 사용은 상품 허가이므로 그대로 둡니다. 샛길에서의 보험: `Travel` 명령은 검증 단계에서 `RejectCode::Other`와 문구 "No insurance on a trail."로 거부합니다. 미리보기 `quote`는 보험료를 0으로 보여줍니다. 상인: `buy_protection`(`merchants/job_trip.rs:259`)은 길을 받아서 샛길에서는 보험을 사지 않습니다.

- [ ] **1단계: 먼저 목록 작성.** `grep -rn "tolls.tariff\|\.tariff\[\|toll_rate\|specialty_surcharge\|license_row\|trade_license_needed\|insurance\|buy_protection" engine/fes-sim/src --include=*.rs`. 파일 목록 밖에 알려진 관세 위치: `merchants/flow_job/imports.rs:63`, `merchants/aggregate/carriage.rs:423`, `job_requests.rs:255`, `job_search.rs:424`와 `:693`, `job_beyond.rs:235`(여기의 기억 저장소(memo)는 노드 단위입니다. 값을 도착 길마다 구해야 하고 memo 키를 넓혀야 합니다), `job_carry.rs:72`, `job_facility.rs:197`, `job_freight/payments.rs:222`. `world/extras.rs`와 `merchants/system.rs`는 세율을 담고만 있습니다. 찾은 항목마다 보고서에 한 줄씩 적습니다. 길마다 부과하거나 확인함(여기서 변경), 또는 길과 무관함(이유와 함께 변경 없음)입니다. 여러 길에 걸친 여정의 값을 매기는 곳은 도착하는 길마다 규칙을 적용합니다(설계서 5.5 마지막 문단). 어떤 곳에서 도착 길을 알 수 없으면 `BLOCKED`와 그 위치를 적고 멈춥니다.
- [ ] **2단계: 실패하는 테스트:**
  - `player_pays_no_tariff_by_trail_and_pays_it_by_road`: 같은 짐, 같은 목적지 노드를 두 표본에서 각각 샛길과 도로로 갑니다. 샛길에서는 `TripQuote.toll == 0`, 도로에서는 `> 0`입니다.
  - `no_specialty_surcharge_by_trail`.
  - `player_without_a_licence_may_leave_by_trail_with_cargo`와 `..._may_not_by_road`.
  - `insurance_on_a_trail_is_refused`: 샛길에서 보험을 붙인 `Travel` 명령은 `RejectCode`로 거부되고 아무것도 움직이지 않습니다. 호위는 받아들입니다.
  - `trail_danger_is_the_highest`: 같은 짐의 습격 확률이 같은 지역으로 가는 산길보다 샛길에서 더 높습니다.
  - `merchant_without_a_licence_crosses_a_border_by_trail_only`(`may_go`)와 `a_merchant_out_of_range_still_may_not_go`(`in_range` 부분은 그대로입니다).
  - `merchant_trip_charges_carry_no_tariff_on_a_trail`, `a_merchant_buys_no_insurance_on_a_trail`.
  - 흐름 무역(`flow_job/imports.rs`), 의뢰 배달(`job_requests.rs`), 운송 견적(`aggregate/carriage.rs`)에서 샛길 도착에 관세가 없음을 각각 테스트 하나씩.
  - `a_trail_is_not_water`: 뱃삯이 없고, 배가 필요 없고, 양 끝에 항구가 필요 없습니다.
  - 검토 집중 4: `tariff_is_skipped_on_the_trail_leg_only`(샛길 다음에 도로, 도착 두 번).
  - 검토 집중 5: `a_trail_trip_survives_save_and_load`(같은 도착 턴, 같은 주화).
  - 보존: 상인이 샛길을 쓰는 표본에서 10주 동안, 이동 때문에 전체 주화와 전체 상품이 바뀌지 않습니다(생산과 소비는 기존 보존 테스트 방식으로 계산에 넣습니다).
  - 속성 테스트: 무작위 짐에 대해 샛길의 `toll`은 0입니다. 요금과 호위는, 같은 턴과 비용의 길이 지형은 Road이고 위험도는 Trail인 쌍둥이 표본에서의 같은 여행과 같습니다.
- [ ] **3단계:** `cargo nextest run -p fes-sim --test integration --all-features -j 4 -E 'test(/trails_back_way::/)'`를 실행해 실패를 확인합니다.
- [ ] **4단계:** 목록에 있는 위치들에 구현합니다.
- [ ] **5단계:** 다시 실행해 통과를 확인합니다. 커밋합니다.

### 작업 6: 길을 쓰는 기능 점검과 지도 화면 데이터

**파일:**
- 수정: `engine/fes-sim/src/views.rs`(548 근처의 지도 view)와 그 view 타입
- 테스트: `engine/fes-sim/tests/trails_consumers.rs`(`tests/main.rs`에 추가)

**인터페이스:**
- 지도 view에 길마다 만드는 것: `trail: bool`, 그리고 샛길이면 `tiles: Vec<[i32; 2]>`(경로를 따라가는 축 좌표 `q, r`). 그리고 클라이언트용 타일 격자 view 하나: `cols`, `rows`, `wrap`, 타일마다 `terrain`, `river`, `node`(번호 또는 -1). `MapRouteView`는 지금 `Copy`입니다(`views.rs:498`). `Copy`를 빼고 사용하는 곳을 고칩니다. `web/src/sim/schema.ts:379`와 그 안의 네 항목짜리 `TERRAIN_NAMES`를 갱신합니다. `views.rs`와 `world/mod.rs`는 700줄에 가깝습니다. 새 view 코드는 새 파일 `views/trails.rs`에 둡니다.

- [ ] **1단계:** 설계서 7절의 목록을 소비 기능 하나씩 점검합니다. 각 항목마다 코드를 읽고, 보고서에 "변경 없이 동작함", "샛길을 건너뜀", "변경함" 중 하나를 파일과 줄 번호, 이유와 함께 적습니다. 바꿔야 하는데 작업 4와 5에 없는 소비 기능은 여기서 테스트 하나와 함께 바꿉니다.
- [ ] **2단계: 실패하는 테스트:** `a_merchant_carries_goods_over_a_trail`(서로 다른 도시의 두 마을, 샛길 비용보다 큰 가격 차이, 둘 사이에 도로 없음: 상품이 샛길의 턴 수 안에 도착합니다), `the_request_board_sees_a_neighbour_over_a_trail`(`request.reach_turns` 안에서), `ways_home_use_trails`(받아들인 동작이며, 바뀌면 드러나도록 고정합니다), `the_map_view_lists_trails_with_their_tiles`, `the_tile_view_matches_the_file`.
- [ ] **3단계:** `cargo nextest run -p fes-sim --test integration --all-features -j 4 -E 'test(/trails_consumers::/)'`를 실행해 실패를 확인하고, 구현하고, 다시 실행해 통과를 확인합니다.
- [ ] **4단계:** 최종 보고서: `FOR THE CLOUD`(clippy, 기본 테스트 묶음, 인접 테스트 묶음. 바뀔 것으로 예상되는 기록 고정 데이터와 이유: 길 개수, 데이터 해시, 세계 해시, `data/free`와 `data/fullscale`의 상인·가격 고정 데이터), 그리고 M3 합류를 기다리는 측정 두 가지(`data/fullscale`에서 상인 처리 시간의 전후, 샛길로 옮겨 가는 무역 비중과 관세 수입의 전후). 마지막 줄은 `END OF REPORT`입니다.
- [ ] **5단계:** 커밋합니다.

## 이 계획에 없는 것

클라이언트에서 샛길 그리기, 타일을 생성하는 대신 타일 파일을 읽는 클라이언트(M3 이후 V44 적응 작업), 샛길에서 적발되거나 벌금을 무는 것, 샛길을 따라 도로 건설, 타일의 내용물, 임시값의 균형 조정.
