#!/bin/sh
# Sur le PC : récupère la dernière copie de la base. Les copies locales de plus
# de sept jours sont effacées, même si le minipc ne répond pas.
set -eu
umask 077
dossier="${1:-$HOME/Sauvegardes/hack-runique}"
mkdir -p "$dossier"
find "$dossier" -name 'hack-*.db' -mtime +6 -delete

ssh minipc 'docker exec hack-site-1 sh -c "cat \"\$(ls /app/data/sauvegardes/hack-*.db | tail -n 1)\""' \
    > "$dossier/en-cours.tmp"
if [ "$(head -c 15 "$dossier/en-cours.tmp")" != "SQLite format 3" ]; then
    rm -f "$dossier/en-cours.tmp"
    echo "Aucune copie récupérée." >&2
    exit 1
fi
mv "$dossier/en-cours.tmp" "$dossier/hack-$(date +%Y-%m-%d).db"
echo "Copie rangée dans $dossier."
