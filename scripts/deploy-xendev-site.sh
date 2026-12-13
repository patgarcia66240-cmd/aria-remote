#!/usr/bin/env bash
# Redéploie le site vitrine xendev.eu sur le VPS Hostinger.
#
# Le projet Docker « xendev-site » (service « site ») télécharge le dossier site/ de la branche main
# au démarrage du conteneur (voir docker-compose.yml du projet). Redéployer = redémarrer le projet.
# Les règles Traefik et le fichier Compose ne sont pas modifiés.
#
# Prérequis : accès SSH root au VPS (clé déjà configurée), Docker Compose installé sur le VPS.
# Usage : ./scripts/deploy-xendev-site.sh
# Variables facultatives : VPS_HOST (défaut srv760758.hstgr.cloud), VPS_USER (défaut root),
#                          PROJECT_DIR (défaut /docker/xendev-site), SITE_URL (défaut https://www.xendev.eu/)

set -euo pipefail

VPS_HOST="${VPS_HOST:-srv760758.hstgr.cloud}"
VPS_USER="${VPS_USER:-root}"
PROJECT_DIR="${PROJECT_DIR:-/docker/xendev-site}"
SITE_URL="${SITE_URL:-https://www.xendev.eu/}"

echo "==> Vérification de la branche main (site/index.html)"
main_check="$(curl -fsSL https://codeload.github.com/patgarcia66240-cmd/aria-remote/tar.gz/refs/heads/main \
  | tar -xzO --wildcards '*/site/index.html' | grep -c 'p-mydoctors' || true)"
if [ "$main_check" -lt 1 ]; then
  echo "Avertissement : main ne contient pas encore la section MyDoctors. Déploiement annulé." >&2
  exit 1
fi

echo "==> Redémarrage du projet xendev-site sur ${VPS_USER}@${VPS_HOST}"
ssh "${VPS_USER}@${VPS_HOST}" "cd '${PROJECT_DIR}' && docker compose restart site && docker compose ps"

echo "==> Attente de l'état healthy du conteneur"
for _ in $(seq 1 12); do
  state="$(ssh "${VPS_USER}@${VPS_HOST}" "docker inspect --format '{{.State.Health.Status}}' xendev-site-site-1" 2>/dev/null || true)"
  [ "$state" = "healthy" ] && break
  sleep 5
done
echo "État : ${state:-inconnu}"

echo "==> Vérification de ${SITE_URL}"
page="$(curl -fsSL -m 20 "$SITE_URL" || true)"
if printf '%s' "$page" | grep -q 'Cinq projets' && printf '%s' "$page" | grep -q 'p-mydoctors'; then
  echo "OK : « Cinq projets » et la section MyDoctors sont en ligne."
else
  echo "Attention : le texte attendu n'est pas (encore) visible sur ${SITE_URL}. Vérifie dans un navigateur." >&2
  exit 2
fi
