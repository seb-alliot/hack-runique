#!/bin/sh
# Coupe les conteneurs du site du réseau local et du minipc. Internet reste
# ouvert pour le site et le tunnel : courriels et Cloudflare. Le bac à sable
# n'y a pas accès non plus, par son réseau `internal`. Peut être relancé sans
# risque.
set -eu

regle() {
    iptables -C "$@" 2>/dev/null || iptables -I "$@"
}

iptables -N DOCKER-USER 2>/dev/null || true

for pont in br-hack br-bac; do
    # Vers les réseaux privés, sauf entre les conteneurs du même pont.
    for reseau in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 169.254.0.0/16 100.64.0.0/10; do
        regle DOCKER-USER -i "$pont" ! -o "$pont" -d "$reseau" -m conntrack --ctstate NEW -j DROP
    done

    # Vers le minipc lui-même, quelle que soit son adresse.
    regle INPUT -i "$pont" -m conntrack --ctstate NEW -j DROP

    echo "Pare-feu en place pour $pont."
done
