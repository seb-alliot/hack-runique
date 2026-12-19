#!/bin/sh
# Pare-feu, puis conteneurs. Avec le tunnel : sudo ./lancer.sh --profile tunnel
set -eu
cd "$(dirname "$0")"
umask 077
./pare-feu.sh

# Compose refuse de démarrer si le fichier manque.
[ -f bac.env ] || : > bac.env
docker compose run --rm -T --no-deps site hack bac-env > bac.env.neuf
mv bac.env.neuf bac.env

docker compose "$@" up -d
