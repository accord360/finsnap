#!/usr/bin/env bash
# Copies this app's k8s tree into the infra repo's ArgoCD workloads directory, so
# ArgoCD deploys the exact manifests validated locally with Tilt. ArgoCD's finsnap
# Application points at overlays/cluster.
#
# Only base/ + overlays/ + this README are copied (the portable deployment
# context). This script is not; the Tiltfile lives at the repo root and is never
# in scope. Override the infra repo location with INFRA_REPO=/path/to/awwwkshay-infra.
#
# Typical flow (can be automated in CI): build + push images, run
# `kustomize edit set image ...` in base/, run this script, open a PR against the
# target infra branch (dev/qa/main).
set -euo pipefail

SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"                  # finsnap-mono/k8s
INFRA_REPO="${INFRA_REPO:-$SRC/../../awwwkshay-infra}"
DEST="$INFRA_REPO/k8s/argocd/workloads/finsnap"

if [ ! -d "$INFRA_REPO/k8s/argocd" ]; then
  echo "error: infra repo not found at $INFRA_REPO (set INFRA_REPO=...)" >&2
  exit 1
fi

mkdir -p "$DEST"
rsync -a --delete "$SRC/base" "$SRC/overlays" "$DEST/"
rsync -a "$SRC/README.md" "$DEST/README.md"

echo "Synced $SRC -> $DEST"
echo "Review the diff in $INFRA_REPO and open a PR against the target env branch."
