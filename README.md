# Calmate

친구와 하루 칼로리를 같이 관리하는 자체 호스팅 PWA. 식사 사진은 폰에서 바로 누끼를 따 스티커가 되고, 친구와 서로의 기록을 보고 고치고 반응을 보낸다.
설계: [docs/design.md](docs/design.md)

> 지금은 **시범판(0.1.0)** 이다. 음식 이름·칼로리는 직접 적는다. AI 인식(노트북 워커)과 영양 DB는 다음 단계.

## NAS 설치 (DS918+, Docker)

이미지는 `main`에 push될 때 GitHub Actions가 만들어 `ghcr.io/aceh0725-code/calmate`에 올린다. NAS에서 직접 빌드해도 된다.

1. 폴더를 하나 만들고 `docker-compose.yml`을 넣은 뒤 `docker compose up -d`.
   - NAS에서 직접 빌드하려면 저장소를 받아 그 폴더에서 `docker build -t ghcr.io/aceh0725-code/calmate:latest .` 후 `docker compose up -d`.
2. 사용자 추가 (비밀번호는 입력창에 적고 Enter, 8자 이상):
   ```sh
   docker compose run --rm -i calmate adduser <이름> <목표kcal>
   ```
3. 두 사람 묶기 (서로의 기록을 보고 고칠 수 있게 된다):
   ```sh
   docker compose run --rm calmate pair <이름1> <이름2>
   ```
4. HTTPS: `sudo tailscale serve --bg --https=<포트> http://127.0.0.1:8092`
   (포트 8092가 이미 쓰이면 `.env`에 `CALMATE_PORT=...`). 폰에서 그 주소를 열고 "홈 화면에 추가".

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
- onnxruntime-web (MIT), tract (MIT/Apache-2.0).
- 화면 구성은 nosh·CalJimi를 참고했지만 그 앱들의 코드·그림·문구는 쓰지 않았다. 아이콘은 직접 그렸다.
