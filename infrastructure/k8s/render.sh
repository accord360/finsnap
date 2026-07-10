#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT="${1:-$ROOT/rendered}"

required_vars=(
  K8S_NAMESPACE
  API_IMAGE
  WEB_IMAGE
  POSTGRES_IMAGE
  IMAGE_PULL_POLICY
  API_REPLICAS
  WEB_REPLICAS
  POSTGRES_STORAGE_SIZE
  ENABLE_IMAGE_PULL_SECRET
  HOST
  PORT
  RUST_LOG
  CORS_ALLOWED_ORIGINS
  OTLP_ENDPOINT
  GOOGLE_CLIENT_ID
  POSTGRES_USER
  POSTGRES_PASSWORD
  POSTGRES_DB
  DATABASE_URL
  JWT_SECRET
  SMTP_PORT
  SMTP_FROM_NAME
  ENABLE_INGRESS
)

for var in "${required_vars[@]}"; do
  if [[ -z "${!var:-}" ]]; then
    echo "Missing required environment variable: $var" >&2
    exit 1
  fi
done

split_image() {
  local image="$1"
  local name="$image"
  local tag="latest"

  if [[ "$image" == *:* && "${image##*:}" != *"/"* ]]; then
    name="${image%:*}"
    tag="${image##*:}"
  fi

  printf '%s %s\n' "$name" "$tag"
}

read -r API_IMAGE_NAME API_IMAGE_TAG < <(split_image "$API_IMAGE")
read -r WEB_IMAGE_NAME WEB_IMAGE_TAG < <(split_image "$WEB_IMAGE")
read -r POSTGRES_IMAGE_NAME POSTGRES_IMAGE_TAG < <(split_image "$POSTGRES_IMAGE")

export API_IMAGE_NAME API_IMAGE_TAG
export WEB_IMAGE_NAME WEB_IMAGE_TAG
export POSTGRES_IMAGE_NAME POSTGRES_IMAGE_TAG
GHCR_REGISTRY="${GHCR_REGISTRY:-ghcr.io}"
INGRESS_RESOURCE=""
IMAGE_PULL_SECRET_RESOURCE=""
IMAGE_PULL_SECRET_PATCHES=""

if [[ "${ENABLE_IMAGE_PULL_SECRET}" == "true" ]]; then
  : "${IMAGE_PULL_SECRET_NAME:?Missing required environment variable: IMAGE_PULL_SECRET_NAME}"
  : "${GHCR_USERNAME:?Missing required environment variable: GHCR_USERNAME}"
  : "${GHCR_TOKEN:?Missing required environment variable: GHCR_TOKEN}"
  GHCR_AUTH="$(printf '%s:%s' "$GHCR_USERNAME" "$GHCR_TOKEN" | base64 | tr -d '\n')"
  IMAGE_PULL_SECRET_RESOURCE="  - registry-secret.yaml"
  IMAGE_PULL_SECRET_PATCHES="$(cat <<PATCH
  - target:
      kind: Deployment
      name: finsnap-api
    patch: |-
      - op: add
        path: /spec/template/spec/imagePullSecrets
        value:
          - name: ${IMAGE_PULL_SECRET_NAME}
  - target:
      kind: Deployment
      name: finsnap-web
    patch: |-
      - op: add
        path: /spec/template/spec/imagePullSecrets
        value:
          - name: ${IMAGE_PULL_SECRET_NAME}
  - target:
      kind: StatefulSet
      name: finsnap-postgres
    patch: |-
      - op: add
        path: /spec/template/spec/imagePullSecrets
        value:
          - name: ${IMAGE_PULL_SECRET_NAME}
PATCH
)"
fi
export GHCR_REGISTRY GHCR_AUTH IMAGE_PULL_SECRET_RESOURCE IMAGE_PULL_SECRET_PATCHES

if [[ "${ENABLE_INGRESS}" == "true" ]]; then
  : "${INGRESS_CLASS_NAME:?Missing required environment variable: INGRESS_CLASS_NAME}"
  : "${WEB_HOST:?Missing required environment variable: WEB_HOST}"
  : "${API_HOST:?Missing required environment variable: API_HOST}"
  INGRESS_RESOURCE="  - ingress.yaml"
fi
export INGRESS_RESOURCE

vars='$K8S_NAMESPACE $API_IMAGE_NAME $API_IMAGE_TAG $WEB_IMAGE_NAME $WEB_IMAGE_TAG $POSTGRES_IMAGE_NAME $POSTGRES_IMAGE_TAG $IMAGE_PULL_POLICY $API_REPLICAS $WEB_REPLICAS $POSTGRES_STORAGE_SIZE $HOST $PORT $RUST_LOG $CORS_ALLOWED_ORIGINS $OTLP_ENDPOINT $GOOGLE_CLIENT_ID $GOOGLE_DESKTOP_CLIENT_ID $FACEBOOK_APP_ID $POSTGRES_USER $POSTGRES_PASSWORD $POSTGRES_DB $DATABASE_URL $JWT_SECRET $GOOGLE_CLIENT_SECRET $GOOGLE_DESKTOP_CLIENT_SECRET $FACEBOOK_APP_SECRET $SMTP_HOST $SMTP_PORT $SMTP_USERNAME $SMTP_PASSWORD $SMTP_FROM $SMTP_FROM_NAME $INGRESS_CLASS_NAME $WEB_HOST $API_HOST $INGRESS_RESOURCE $IMAGE_PULL_SECRET_NAME $GHCR_REGISTRY $GHCR_USERNAME $GHCR_TOKEN $GHCR_AUTH $IMAGE_PULL_SECRET_RESOURCE $IMAGE_PULL_SECRET_PATCHES'

render_template() {
  local template="$1"
  local output="$2"
  local temp="${output}.tmp"

  if command -v envsubst >/dev/null 2>&1; then
    envsubst "$vars" < "$template" > "$temp"
  else
    perl -pe 's/\$\{([A-Za-z_][A-Za-z0-9_]*)\}/exists $ENV{$1} ? $ENV{$1} : ""/ge' \
      < "$template" > "$temp"
  fi

  if [[ -f "$output" ]] && cmp -s "$temp" "$output"; then
    rm -f "$temp"
  else
    mv "$temp" "$output"
  fi
}

mkdir -p "$OUT"

copy_if_changed() {
  local input="$1"
  local output="$2"

  if [[ -f "$output" ]] && cmp -s "$input" "$output"; then
    return
  fi

  cp "$input" "$output"
}

copy_if_changed "$ROOT/namespace.yaml" "$OUT/namespace.yaml"
copy_if_changed "$ROOT/postgres.yaml" "$OUT/postgres.yaml"
copy_if_changed "$ROOT/api.yaml" "$OUT/api.yaml"
copy_if_changed "$ROOT/web.yaml" "$OUT/web.yaml"

render_template "$ROOT/templates/configmap.yaml.tpl" "$OUT/configmap.yaml"
render_template "$ROOT/templates/secret.yaml.tpl" "$OUT/secret.yaml"
render_template "$ROOT/templates/kustomization.yaml.tpl" "$OUT/kustomization.yaml"

if [[ "${ENABLE_IMAGE_PULL_SECRET}" == "true" ]]; then
  render_template "$ROOT/templates/registry-secret.yaml.tpl" "$OUT/registry-secret.yaml"
else
  rm -f "$OUT/registry-secret.yaml"
fi

if [[ "${ENABLE_INGRESS}" == "true" ]]; then
  render_template "$ROOT/templates/ingress.yaml.tpl" "$OUT/ingress.yaml"
else
  rm -f "$OUT/ingress.yaml"
fi

echo "Rendered Kubernetes manifests to $OUT"
echo "Apply with: kubectl apply -k $OUT"
