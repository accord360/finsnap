#!/usr/bin/env bash
set -euo pipefail

OWNER="${GHCR_OWNER:-awwwkshay}"
REGISTRY="${GHCR_REGISTRY:-ghcr.io}"
VERSION="${VERSION:-$(git rev-parse --short=12 HEAD)}"
API_IMAGE="${API_IMAGE:-$REGISTRY/$OWNER/finsnap-api}"
WEB_IMAGE="${WEB_IMAGE:-$REGISTRY/$OWNER/finsnap-web}"
FINSNAP_API_BASE="${FINSNAP_API_BASE:-}"
GOOGLE_CLIENT_ID="${GOOGLE_CLIENT_ID:-}"
GOOGLE_DESKTOP_CLIENT_ID="${GOOGLE_DESKTOP_CLIENT_ID:-}"
FACEBOOK_APP_ID="${FACEBOOK_APP_ID:-}"

docker buildx inspect >/dev/null 2>&1 || docker buildx create --use

docker buildx build \
  --file apps/finsnap-api/Dockerfile.api \
  --tag "$API_IMAGE:$VERSION" \
  --tag "$API_IMAGE:latest" \
  --push \
  .

docker buildx build \
  --file apps/finsnap-ui/Dockerfile.web \
  --build-arg "FINSNAP_API_BASE=$FINSNAP_API_BASE" \
  --build-arg "GOOGLE_CLIENT_ID=$GOOGLE_CLIENT_ID" \
  --build-arg "GOOGLE_DESKTOP_CLIENT_ID=$GOOGLE_DESKTOP_CLIENT_ID" \
  --build-arg "FACEBOOK_APP_ID=$FACEBOOK_APP_ID" \
  --tag "$WEB_IMAGE:$VERSION" \
  --tag "$WEB_IMAGE:latest" \
  --push \
  .

printf 'Pushed:\n'
printf '  %s:%s\n' "$API_IMAGE" "$VERSION"
printf '  %s:latest\n' "$API_IMAGE"
printf '  %s:%s\n' "$WEB_IMAGE" "$VERSION"
printf '  %s:latest\n' "$WEB_IMAGE"
