# PWA build: Svelte app bundled by Vite, then gzip so the server sends small files.
FROM node:22-alpine AS web
WORKDIR /w
COPY web-src/package.json web-src/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web-src/ .
COPY VERSION ./VERSION
RUN npm run build \
 && find dist -type f \( -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.svg' -o -name '*.wasm' -o -name '*.onnx' -o -name '*.webmanifest' \) -exec gzip -k -9 {} +

# Static musl binary on an empty base image. Built for linux/amd64 (DS918+).
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev gcc g++
WORKDIR /src
COPY server/ ./server/
RUN cd server && cargo build --release --locked && cp target/release/calmate /calmate

FROM scratch
COPY --from=build /calmate /calmate
COPY --from=web /w/dist /web
ENV CALMATE_DATA=/data CALMATE_WEB=/web CALMATE_BIND=0.0.0.0:8080
EXPOSE 8080
VOLUME /data
ENTRYPOINT ["/calmate"]
CMD ["serve"]
