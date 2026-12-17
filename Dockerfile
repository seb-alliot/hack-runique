# syntax=docker/dockerfile:1

# ── Construction ─────────────────────────────────────────────────────────────
FROM rust:1.94-slim-bookworm AS construction

RUN apt-get update && apt-get install -y \
    pkg-config libssl-dev cmake perl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /src
COPY . .

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p hack -p migration && \
    cp target/release/hack target/release/migration /usr/local/bin/ && \
    cp -r "$(find /usr/local/cargo/git/checkouts -type d -path '*/runique/static' | head -n 1)" /tmp/runique-static

# ── Exécution ────────────────────────────────────────────────────────────────
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin hack \
    && install -d -o hack -g hack /app/data

COPY --from=construction /usr/local/bin/hack /usr/local/bin/migration /usr/local/bin/
# Les fichiers statiques du framework, du commit avec lequel le site est compilé.
COPY --from=construction /tmp/runique-static /app/runique/static
COPY templates /app/templates
COPY static /app/static

WORKDIR /app
USER hack

ENV IP_SERVER=0.0.0.0 \
    PORT=3100 \
    STATIC_RUNIQUE_PATH=/app/runique/static \
    DB_ENGINE=sqlite \
    DB_NAME=/app/data/hack.db \
    DATABASE_URL=sqlite:///app/data/hack.db?mode=rwc

CMD ["sh", "-c", "migration up && exec hack"]
