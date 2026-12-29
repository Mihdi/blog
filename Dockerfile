FROM rust:1-alpine AS build
RUN rustup target add wasm32-unknown-unknown
# Has to be the version that crates/client/Cargo.toml asks for.
RUN cargo install wasm-bindgen-cli --version 0.2.131 --locked
ARG BINARYEN=version_130
RUN wget -qO- "https://github.com/WebAssembly/binaryen/releases/download/$BINARYEN/binaryen-$BINARYEN-$(uname -m)-linux.tar.gz" \
    | tar -xz -C /usr/local --strip-components=1
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p api -p web \
    && scripts/assets.sh \
    && scripts/samples.sh \
    && mkdir /out && cp target/release/blog-api target/release/blog-web /out/
# Compressed once here, so nothing is compressed again for each visitor.
RUN rm -r crates/web/assets/css crates/web/assets/js \
    && find crates/web/assets \( -name '*.css' -o -name '*.js' -o -name '*.wasm' \) \
        -exec gzip -9k {} +

FROM alpine:3 AS base
RUN adduser -D -u 10001 blog

FROM base AS api
RUN install -d -o blog /data/media
COPY --from=build /out/blog-api /usr/local/bin/
COPY --from=build /src/samples/dist /samples
USER blog
EXPOSE 8000 9100
HEALTHCHECK --interval=10s --start-period=20s CMD wget -qO /dev/null http://127.0.0.1:8000/healthz
CMD ["blog-api"]

FROM base AS web
COPY --from=build /out/blog-web /usr/local/bin/
COPY --from=build /src/crates/web/assets /srv/assets
COPY theme.toml /srv/theme.toml
ENV ASSETS_DIR=/srv/assets THEME_FILE=/srv/theme.toml
USER blog
EXPOSE 3000
HEALTHCHECK --interval=10s --start-period=10s CMD wget -qO /dev/null http://127.0.0.1:3000/healthz
CMD ["blog-web"]
