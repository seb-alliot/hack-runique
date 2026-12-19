#!/bin/sh
# Sur le minipc, en root : copie la dernière sauvegarde du site sur la clé USB
# nommée SAUVEGARDE et garde les sept plus récentes. La clé n'est montée que le
# temps de la copie. Sans la clé, le script échoue et n'écrit rien.
set -eu
umask 077
source=/var/lib/docker/volumes/hack_donnees/_data/sauvegardes
cle=/mnt/sauvegarde-hack

derniere=$(find "$source" -maxdepth 1 -type f -name 'hack-*.db' -mtime -2 | sort | tail -n 1)
if [ -z "$derniere" ]; then
    echo "Aucune sauvegarde de moins de deux jours dans $source." >&2
    exit 1
fi
nom=$(basename "$derniere")

mkdir -p "$cle"
mount -t ext4 -o nosuid,nodev,noexec LABEL=SAUVEGARDE "$cle"
trap 'umount "$cle"' EXIT

cp "$derniere" "$cle/en-cours.tmp"
sync -f "$cle/en-cours.tmp"
cmp "$derniere" "$cle/en-cours.tmp"
mv "$cle/en-cours.tmp" "$cle/$nom"

# La date est dans le nom : les premières de la liste sont les plus anciennes.
find "$cle" -maxdepth 1 -name 'hack-*.db' | sort | head -n -7 | while read -r ancienne; do
    rm -f "$ancienne"
done
echo "$nom copiée sur la clé."
