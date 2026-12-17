#!/bin/sh
# Pare-feu, puis conteneurs. Avec le tunnel : sudo ./lancer.sh --profile tunnel
set -eu
cd "$(dirname "$0")"
./pare-feu.sh
docker compose "$@" up -d
