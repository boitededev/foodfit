# Image de production FitFood v2 : binaire Rust (assets PWA & base Ciqual embarqués).
FROM rust:1-bookworm AS build
WORKDIR /src

# Cache des dépendances Cargo
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src static && echo 'fn main() {}' > src/main.rs
RUN cargo build --release && rm -rf src

# Compilation réelle + tests unitaires et d'intégration
COPY src ./src
COPY static ./static
RUN touch src/main.rs && cargo test --release && cargo build --release

# Image minimale avec glibc + libgcc + certificats CA (Google Health / Open Food Facts)
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/fitfood /fitfood
ENV ADDR=:8090 DATA_DIR=/data
EXPOSE 8090
ENTRYPOINT ["/fitfood"]
