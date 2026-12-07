# Calmate 설계 (초안 v0.1, 2026-12-07)

> 저장소: https://github.com/aceh0725-code/Calmate (공개). 나(갤럭시)와 친구(아이폰)가 서로의 식사를 스티커처럼 보고, 하루 칼로리를 같이 관리하는 자체 호스팅 PWA.
> 아이디어 출처: nosh(음식 사진이 테두리 있는 스티커로 붙는 UI), CalJimi(好友 공유·감독). 두 앱의 코드·에셋·API는 쓰지 않는다.

## 1. 원칙

- **유료 서비스 0원.** AI는 노트북(Snapdragon X Elite)에서, 나머지는 DS918+에서.
- **최소 자원.** NAS 상주 메모리 목표 30MB 이하, 컨테이너 1개, 프로세스 1개.
- **AI는 보조.** AI가 늦거나 꺼져 있어도 기록은 즉시 저장된다. 칼로리 숫자는 AI가 아니라 영양 DB가 정한다. 사용자가 항상 최종 확인한다.

## 2. 구성

```
 [갤럭시 PWA]  [아이폰 PWA]
        \        /
     HTTPS (photos-rs와 같은 방식: Tailscale HTTPS 또는 DSM 역방향 프록시)
          |
 ┌────────▼─────────── DS918+ Docker ───────────┐
 │ calmate (Rust 실행 파일 1개)                  │
 │  - axum: REST API + SSE + 정적 PWA 파일 서빙  │
 │  - SQLite(WAL): 사용자·식사·영양 DB·작업 큐   │
 │  - Web Push(VAPID) 발송                       │
 │  - ./data/photos, ./data/stickers (WebP)      │
 └────────▲─────────────────────────────────────┘
          | 노트북이 NAS로 접속(pull, long-poll). 노트북 쪽에 열린 포트 없음
 ┌────────┴──── 노트북 (Windows ARM64) ─────────┐
 │ calmate-worker (Rust 실행 파일)              │
 │  - 일감이 있을 때만 llama-server 실행, 5분 쉬면 종료 │
 │  - Qwen3-VL-4B Q4 (-t 8 --image-max-tokens 256)   │
 │  - 누끼(배경 제거) 모델 → 스티커 WebP              │
 └──────────────────────────────────────────────┘
```

| 부분 | 선택 | 이유 |
|---|---|---|
| 서버 | Rust + axum + tokio | photos-rs와 같은 스택. 정적 바이너리, 상주 10~20MB |
| DB | SQLite (rusqlite, WAL, FTS5) | 사용자 2명. Postgres 컨테이너(100MB+)가 필요 없다 |
| 이미지 | 폰에서 1024px로 줄여 업로드, 서버는 저장만 | J3455(AVX 없음)에 인코딩 부담을 주지 않는다 |
| 실시간 | SSE(앱 열려 있을 때) + Web Push(닫혀 있을 때) | WebSocket보다 단순·가볍다. 아이폰은 iOS 16.4+ 홈 화면 추가 시 푸시 가능 |
| 클라이언트 | Svelte 5 + Vite PWA | photos-rs와 같은 스택. 런타임이 작다 |
| 컨테이너 | `scratch` + x86_64 musl 정적 바이너리, GitHub Actions → ghcr | 이미지 약 10MB |
| AI 워커 | Rust 실행 파일 + llama.cpp b13045 CPU 빌드 | 벤치마크 결과: 사진당 평균 19초, 최대 4.2GB |

## 3. 식사 기록 흐름

1. **촬영**: PWA가 사진을 1024px JPEG(약 150KB)와 256px 미리보기로 줄여 `POST /api/meals`로 올린다.
2. **즉시 표시**: 서버가 식사를 `pending` 상태로 저장하고 응답한다. 화면에는 흰 테두리 둥근 사각 스티커가 바로 붙는다. 친구에게 SSE/푸시로 알린다.
3. **AI 작업**: 노트북 워커가 `GET /api/worker/next?wait=30`(long-poll)으로 일감을 가져간다.
   - Qwen3-VL-4B에 영어 프롬프트를 보낸다 (형식 `name | portion | grams`, 같은 음식은 한 번만, 최대 12줄, repeat penalty 1.15, 최대 300토큰).
   - 배경 제거 모델로 음식만 오려 투명 WebP 스티커를 만든다 (nosh처럼 흰 외곽선 포함).
   - `POST /api/worker/result`로 결과를 올린다.
4. **매칭**: 서버가 영어 음식 이름을 별칭 표(`food_alias`)로 영양 DB 항목에 연결하고, `grams × 100g당 kcal`로 계산한다. 상태는 `review`가 된다.
5. **확인**: 사용자가 확인 시트에서 음식·양을 고치거나 그대로 확정한다(`confirmed`).
   - 고친 내용은 별칭 표에 학습된다. 예: AI가 "Seafood pancake"라고 하면 다음부터는 바로 "해물파전"이 된다.
6. **공유**: 하루 합계가 갱신되고, 친구 화면에도 스티커와 남은 칼로리가 반영된다.

노트북이 꺼져 있으면 3단계가 대기할 뿐이다. 사용자는 기다리지 않고 직접 음식을 검색해 확정할 수도 있다.

## 4. 데이터 모델 (SQLite)

```sql
users(id, name, password_hash /*argon2id*/, kcal_goal, created_at)
sessions(token_hash, user_id, expires_at)
friendships(user_a, user_b, status /*pending|active*/, created_at)   -- 2인 묶음
invites(code, from_user, expires_at)

meals(id, user_id, eaten_at, meal_type /*아침|점심|저녁|간식*/,
      photo, sticker /*nullable*/, status /*pending|review|confirmed*/,
      board_x, board_y, board_rot, board_scale,   -- 스티커 판 위치
      people /*함께 먹은 인원, 공유 음식은 1/n*/, note)
meal_items(id, meal_id, food_id /*nullable*/, label, grams, kcal, carb, protein, fat,
           source /*ai|user*/)

foods(id, name_ko, kcal_100g, carb_100g, protein_100g, fat_100g, serving_g, src)  -- 식약처 DB
foods_fts(name_ko)                     -- FTS5 검색
food_alias(alias_en, food_id, hits)    -- AI 영어 이름 → foods, 수정으로 학습

jobs(id, meal_id, state /*queued|taken|done|failed*/, taken_at, attempts)
push_subs(id, user_id, endpoint, p256dh, auth)
reactions(id, meal_id, from_user, kind /*응원|경고 등*/, created_at)
```

## 5. API (초안)

| 메서드 | 경로 | 용도 |
|---|---|---|
| POST | `/api/login`, `/api/logout` | 세션 쿠키 |
| GET/PUT | `/api/me` | 목표 칼로리 등 |
| POST | `/api/invites`, `/api/invites/{code}/accept` | 친구 묶기 |
| GET | `/api/days/{date}?user=me\|friend` | 그날 식사·스티커·합계 |
| POST | `/api/meals` (multipart) | 사진 업로드 → pending |
| PATCH | `/api/meals/{id}` | 항목 수정·확정, 스티커 위치 |
| DELETE | `/api/meals/{id}` | 삭제 |
| GET | `/api/foods?q=` | 영양 DB 검색 (FTS5) |
| POST | `/api/meals/{id}/reactions` | 친구 반응 |
| GET | `/api/events` | SSE 스트림 |
| POST | `/api/push/subscribe` | Web Push 등록 |
| GET | `/api/worker/next?wait=30` | 워커 long-poll (워커 토큰 인증) |
| POST | `/api/worker/result` | 인식 결과 + 스티커 |

## 6. PWA 화면

1. **오늘**: 식사 스티커가 붙은 하루 보드(nosh 스타일)와 남은 칼로리 링. 끼니별로 묶어 보여 준다.
2. **촬영/업로드**: 카메라 또는 앨범에서 선택.
3. **확인 시트**: AI가 찾은 항목, 그램 조절, 음식 검색으로 교체, 함께 먹은 인원.
4. **친구**: 친구의 오늘 보드, 두 사람 진행률 비교, 반응 보내기.
5. **기록**: 달력, 주간 합계와 추이.
6. **설정**: 목표 칼로리, 친구 초대 링크, 알림.

**PWA라서 빼는 CalJimi 기능**: 배달앱 잠금, 스크린샷 인식, 춤 알람. 아이폰에서 불가능하거나 네이티브 앱이 필요하다.

## 7. 메모리·성능 예산

| 대상 | 목표 |
|---|---|
| NAS 서버 상주 | ≤ 30MB (SQLite 캐시 포함) |
| 컨테이너 이미지 | ≤ 15MB |
| PWA 첫 로드 (gzip) | ≤ 60KB JS+CSS |
| 사진 업로드 | ≤ 200KB / 장 |
| AI 처리 | 평균 20초 / 장, 노트북 최대 4.2GB (실행 중일 때만) |

## 8. 단계별 진행과 검증

1. **서버 뼈대**: 로그인, 식사 CRUD, SQLite, 정적 파일 서빙.
   → 검증: 통합 테스트, Docker 이미지 크기와 메모리 측정.
2. **영양 DB 적재**: 식약처 데이터를 `foods`에 넣고, 주요 음식 약 300개의 영어 별칭을 시드로 넣는다.
   → 검증: 벤치마크 사진 7장의 AI 출력이 몇 개나 자동 매칭되는지.
3. **노트북 워커**: long-poll, llama-server 자동 실행·종료, 인식.
   → 검증: 벤치마크 사진으로 전체 흐름을 끝까지 실행.
4. **누끼 스티커**: 배경 제거 모델 2~3개를 비교 벤치마크한 뒤 하나를 선택.
   → 검증: 품질과 처리 시간을 사진 7장으로 측정.
5. **PWA 화면**: 오늘 보드, 확인 시트, 친구 화면.
   → 검증: 갤럭시와 아이폰 실기기 확인.
6. **실시간과 푸시**: SSE, Web Push (아이폰 홈 화면 PWA 포함).
7. **배포**: photos-rs와 같은 방식으로 NAS에 올리고 외부 접속 설정.

## 9. 결정된 사항

- **외부 접속 (2026-12-07)**: Tailscale 앱 방식. NAS에서 `tailscale serve`로 HTTPS를 열고, 친구 아이폰은 Tailscale 앱을 설치한 뒤 NAS 노드를 공유받는다(Tailscale "Share node", 무료). 인터넷에는 공개하지 않는다.
  - 아이폰 PWA 푸시는 Tailscale이 켜져 있지 않아도 온다. 푸시는 Apple 서버를 거쳐 오기 때문이다. 다만 앱을 열어 데이터를 받으려면 Tailscale이 연결돼 있어야 한다. iOS Tailscale의 "필요 시 연결(On Demand)"을 켜 두면 편하다.
  - NAS가 푸시를 보내려면 Apple/Google 푸시 서버로 나가는 연결이 필요하다(외부 → NAS로 들어오는 포트는 필요 없음).

- **이름·저장소·빌드 (2026-12-07)**: 이름은 Calmate, 저장소는 `aceh0725-code/Calmate`.
  - photos-rs와 같이 `main`에 push하면 GitHub Actions가 PWA와 서버를 빌드해 ghcr에 올린다(`latest`, `v<VERSION>` 태그). NAS는 받기만 한다.
  - 이미지 이름은 `ghcr.io/aceh0725-code/calmate`(소문자). ghcr는 대문자를 허용하지 않으므로, 워크플로에서 `${{ github.repository }}`를 그대로 쓰지 않는다.
  - linux/amd64, musl 정적 바이너리, `scratch` 이미지.
  - 커밋 작성자는 noreply 주소(`aceh0725-code@users.noreply.github.com`)만 쓴다. 공개 저장소이므로 개인 정보(메일, 비밀값, 사진)는 올리지 않는다.
  - 노트북 워커(Windows ARM64)는 노트북에서 직접 빌드한다.

## 10. 미정 사항

- **영양 DB**: 출처는 공공데이터포털의 "전국통합식품영양성분정보(음식) 표준데이터"(data.go.kr 15100070)로 정했다.
  - 제공기관 식약처, 무료, XLS/CSV/JSON 형식, 수시 갱신(최근 2026-10-06).
  - 파일 다운로드는 5만 건까지이고, 그 이상은 API를 써야 한다.
  - 남은 확인: 데이터셋별 이용허락범위(포털 정책 페이지에서 확인)와 실제 건수. 2단계에서 받을 때 확인한다.
  - 같은 포털에 "가공식품" 데이터(15100066)도 있다. 편의점·포장 식품용으로 나중에 추가할 수 있다.
- **누끼 모델**: 후보는 u2netp, ISNet, BiRefNet-lite (ONNX). Windows ARM64에서 속도와 품질을 비교해야 한다.
