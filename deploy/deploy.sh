#!/usr/bin/env bash
# Compile FitFood pour Linux et envoie le binaire (page et fichiers statiques
# embarqués) sur le serveur, puis redémarre le service.
# Usage : SERVER=utilisateur@hôte ./deploy/deploy.sh
#   GOARCH=arm64 pour une instance ARM (Ampere), amd64 par défaut.
#   DEST=/opt/fitfood par défaut.
# Ne touche ni à .env ni à data/ sur le serveur.
set -euo pipefail
DEST=${DEST:-/opt/fitfood}
ARCH=${GOARCH:-amd64}
SERVER=${SERVER:-alexis@sd-151128}

cd "$(dirname "$0")/.."
go vet ./...
go test ./...
CGO_ENABLED=0 GOOS=linux GOARCH="$ARCH" go build -trimpath -ldflags="-s -w" -o tmp/fitfood-linux ./cmd/fitfood

rsync -az tmp/fitfood-linux "$SERVER:$DEST/fitfood"
ssh "$SERVER" "sudo systemctl restart fitfood && systemctl --no-pager --lines=5 status fitfood"
