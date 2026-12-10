#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
REPO="${RADARR_REPO:-Radarr/Radarr}"
VERSION="$(tr -d '[:space:]' < radarr-openapi.version)"
URL="https://raw.githubusercontent.com/$REPO/$VERSION/src/Radarr.Api.V3/openapi.json"
UPSTREAM="$(mktemp)"
trap 'rm -f "$UPSTREAM"' EXIT

if ! curl -fsSL --retry 3 -o "$UPSTREAM" "$URL"; then
	echo "::error::Could not download the spec of Radarr $VERSION from $URL. Is radarr-openapi.version a release tag?"
	exit 1
fi

if ! cmp -s "$UPSTREAM" radarr-openapi.json; then
	echo "::error::radarr-openapi.json is not the spec of Radarr $VERSION. Run scripts/update-openapi.sh $VERSION instead of editing it."
	exit 1
fi
echo "radarr-openapi.json is the spec of Radarr $VERSION."
