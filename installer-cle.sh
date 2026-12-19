#!/bin/sh
# Sur le minipc, une seule fois : programme copier-sur-cle.sh chaque jour à 20 h.
# Un passage manqué, minipc éteint, est rattrapé au démarrage suivant.
set -eu
cd "$(dirname "$0")"
install -o root -g root -m 755 copier-sur-cle.sh /usr/local/sbin/hack-copier-sur-cle
cat > /etc/systemd/system/hack-sauvegarde.service <<'FIN'
[Unit]
Description=Copie de la base hack-runique sur la clé USB

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/hack-copier-sur-cle
FIN
cat > /etc/systemd/system/hack-sauvegarde.timer <<'FIN'
[Unit]
Description=Copie quotidienne de la base hack-runique sur la clé USB

[Timer]
OnCalendar=*-*-* 20:00:00
Persistent=true

[Install]
WantedBy=timers.target
FIN
systemctl daemon-reload
systemctl enable --now hack-sauvegarde.timer
systemctl start hack-sauvegarde.service
journalctl -u hack-sauvegarde.service -n 5 --no-pager -o cat
