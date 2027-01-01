# The result is one static file, page included, in an image that holds nothing else.
FROM rust:1-alpine AS build
WORKDIR /src
# dependencies first, so that they are built again only when they change
COPY server/Cargo.toml server/Cargo.lock server/
RUN mkdir server/src && echo 'fn main() {}' > server/src/main.rs \
 && cargo build --release --locked --manifest-path server/Cargo.toml
COPY server server
COPY web web
COPY mac/Info.plist mac/
# the Mac app goes into the server when it was built first; the letter in brackets lets it be absent
COPY mac/Info.plist mac/build/iMwassage.dm[g] mac/build/
RUN touch server/src/main.rs \
 && cargo build --release --locked --manifest-path server/Cargo.toml \
 && mkdir /data

# docker build --target binary --output . .   gives the file alone
FROM scratch AS binary
COPY --from=build /src/server/target/release/imwassage /

FROM gcr.io/distroless/static-debian13:nonroot
COPY --from=build /src/server/target/release/imwassage /usr/local/bin/imwassage
COPY --from=build --chown=65532:65532 /data /data
ENV IMWASSAGE_DATA=/data IMWASSAGE_LISTEN=0.0.0.0:8080
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD ["/usr/local/bin/imwassage", "health"]
ENTRYPOINT ["/usr/local/bin/imwassage"]
