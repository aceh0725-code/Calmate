# Calmate

친구와 하루 칼로리를 같이 관리하는 자체 호스팅 PWA. 식사 사진은 폰에서 바로 누끼를 따 스티커가 되고, 친구와 서로의 기록을 보고 고치고 반응을 보낸다.
설계: [docs/design.md](docs/design.md)

> 지금은 **시범판(0.2.0)** 이다. 음식 이름은 직접 적거나 영양 DB에서 고른다. NAS에 AI 파일을 넣어 두면 폰이 찍자마자 음식을 짐작하고, 노트북 AI 워커는 남은 사진을 채운다. AI가 채운 것은 사용자가 확인한다.

## NAS 설치 (DS918+, Docker)

이미지는 `main`에 push될 때 GitHub Actions가 만들어 `ghcr.io/aceh0725-code/calmate`에 올린다. NAS에서 직접 빌드해도 된다.

1. 폴더를 하나 만들고 `docker-compose.yml`을 넣은 뒤 `docker compose up -d`.
   - NAS에서 직접 빌드하려면 저장소를 받아 그 폴더에서 `docker build -t ghcr.io/aceh0725-code/calmate:latest .` 후 `docker compose up -d`.
2. HTTPS: `sudo tailscale serve --bg --https=<포트> http://127.0.0.1:8092`
   (포트 8092가 이미 쓰이면 `.env`에 `CALMATE_PORT=...`). 폰에서 그 주소를 열고 "홈 화면에 추가".
3. 각자 앱에서 가입한다(아이디·닉네임·비밀번호). 친구 추가 화면에서 상대의 초대 코드를 넣어 요청을 보내고, 상대가 수락하면 연결된다. 친구는 여러 명 둘 수 있다.
4. 알림: 메뉴 → "알림 받기". 아이폰은 홈 화면에 추가한 앱에서만 켤 수 있다(iOS 16.4+). NAS는 Apple/Google 푸시 서버로 나가는 연결만 있으면 된다. 서명 키는 데이터 폴더의 `vapid.key`이며, 지우면 모든 폰이 알림을 다시 켜야 한다.

### 관리자 명령

```sh
docker compose run --rm calmate users                      # 아이디, 닉네임, 친구 목록
docker compose run --rm -i calmate passwd <아이디>         # 잊은 비밀번호 재설정 (입력 후 Enter, 8자 이상). 모든 기기에서 로그아웃된다
docker compose run --rm -i calmate adduser <아이디> <목표kcal>  # 앱 가입 대신 직접 만들기
```

### 폰 AI 인식 (선택, 개인용 파일)

폰이 사진을 보고 음식 후보 5개를 띄운다(Chinese-CLIP ViT-B/16 int8, 약 90MB, 첫 사진 때 한 번 받는다). 이름을 안 적고 붙이면 가장 그럴듯한 것이 들어가고 `AI` 표시가 붙는다. 폰이 못 했고 노트북도 꺼져 있으면 NAS가 같은 모델로 채운다(한 장에 수십 초, 그동안만 메모리 약 200MB).

모델과 중국 음식 영양값은 개인 사용 범위의 자료라 저장소에 없다. 다섯 파일을 NAS의 데이터 폴더 아래 `ai/`에 복사하고 컨테이너를 다시 시작한다:

```
data/ai/clip.onnx  text.bin  dishes.json  foods-extra.tsv  aliases-extra.tsv
```

파일이 없으면 이 기능만 꺼지고 나머지는 그대로다. 파일은 로그인한 사용자에게만 내준다.

### AI 워커 (노트북, 선택)

이름 없이 올린 사진을 노트북의 Qwen3-VL이 보고 음식과 양을 채운다. 여러 음식이 섞인 사진과 양은 폰 AI보다 낫다. 노트북이 꺼져 있으면 위의 NAS 인식이 대신한다(AI 파일이 있을 때).

1. NAS에서 토큰 확인: `docker compose run --rm calmate worker-token`
2. 노트북에 llama.cpp(`llama-server`)와 모델 두 파일(Qwen3-VL-4B-Instruct GGUF, mmproj)을 둔다.
3. 같은 저장소를 노트북에서 빌드해 실행한다 (PowerShell):

```powershell
$env:CALMATE_SERVER="https://<NAS 주소>"; $env:CALMATE_WORKER_TOKEN="<토큰>"
$env:CALMATE_LLAMA="C:\path\llama-server.exe"; $env:CALMATE_MODEL="C:\path\Qwen3VL-4B-Instruct-Q4_K_M.gguf"; $env:CALMATE_MMPROJ="C:\path\mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf"
cd server; cargo run --release -- worker   # Windows ARM64: LLVM clang이 PATH에 있어야 한다
```

일감이 있을 때만 모델을 띄우고(약 4GB), 5분 동안 일이 없으면 끈다. 인식할 사진이 없을 때는 최근 이틀 동안 이름이 붙은 식사에 한마디(한국어·중국어)를 써 둔다. 상세 화면에 ✦로 뜬다.

0.1.0에서 올리면 기존 계정과 묶인 친구는 그대로 옮겨진다(닉네임은 기존 이름, 초대 코드는 새로 만든다).

## 개발

```sh
cd server && cargo test          # Windows ARM64에서는 LLVM clang이 PATH에 있어야 한다 (tract)
cd web-src && npm ci && npx vite build
cd server && CALMATE_WEB=../web-src/dist CALMATE_SECURE_COOKIE=0 cargo run -- serve
```

화면만 고칠 때는 `cd web-src && npx vite` (API는 127.0.0.1:8080으로 넘긴다).

## 포함된 제3자 자료

- 누끼 모델 `web-src/public/models/u2netp.onnx`: U²-Net(u2netp, Xuebin Qin 외), Apache-2.0. ONNX 변환본은 rembg 릴리스에서 받았다.
- 손글씨 글꼴 `web-src/public/fonts/calmate-pen.woff2`: 나눔손글씨 펜(Nanum Pen Script, NHN)을 웹용 글자만 남기고 이름을 바꾼 것, SIL OFL 1.1 (`calmate-pen-OFL.txt`).
- 한자 손글씨 글꼴 `web-src/public/fonts/calmate-pen-zh.woff2`: ZCOOL KuaiLe(The ZCOOL KuaiLe Project Authors)에서 자주 쓰는 한자 3,755자만 남긴 것, SIL OFL 1.1 (`calmate-pen-zh-OFL.txt`).
- 영양 DB `server/assets/foods.tsv.gz`: 식품의약품안전처 "전국통합식품영양성분정보(음식) 표준데이터"(공공데이터포털 data.go.kr 15100070)를 `tools/foods.py`로 줄인 것.
- libheif-js (libheif, LGPL-3.0): 갤럭시 HEIC 사진을 브라우저에서 풀 때만 따로 받는 WASM.
- onnxruntime-web (MIT), tract (MIT/Apache-2.0), web-push-native (MIT/Apache-2.0), ureq·rustls (MIT/Apache-2.0).
- 화면 구성은 nosh·CalJimi를 참고했지만 그 앱들의 코드·그림·문구는 쓰지 않았다. 아이콘은 직접 그렸다.
