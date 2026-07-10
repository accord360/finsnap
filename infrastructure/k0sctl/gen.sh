#!/usr/bin/env bash
# Render k0sctl.yaml from `terraform output -json`.
#
# Terraform already writes k0sctl.yaml via the local_file resource on `apply`.
# This script is the standalone fallback: it rebuilds the file from outputs
# alone, so you can regenerate it without re-running apply (or on a machine that
# only has the state, not the working dir file). Requires: terraform, jq.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TF_DIR="${TF_DIR:-${HERE}/../terraform}"
OUT="${OUT:-${HERE}/k0sctl.yaml}"

SSH_USER="${SSH_USER:-root}"
SSH_KEY_PATH="${SSH_KEY_PATH:-~/.ssh/id_ed25519}"

echo ">> reading terraform outputs from ${TF_DIR}" >&2
NODES_JSON="$(terraform -chdir="${TF_DIR}" output -json nodes)"
FIRST_CONTROLLER="$(terraform -chdir="${TF_DIR}" output -raw first_controller_ip)"

{
  cat <<YAML
apiVersion: k0sctl.k0sproject.io/v1beta1
kind: Cluster
metadata:
  name: k0s-ovh
spec:
  hosts:
YAML

  echo "${NODES_JSON}" | jq -r --arg user "${SSH_USER}" --arg key "${SSH_KEY_PATH}" '
    .[] | @text "    - role: \(.role)
      ssh:
        address: \"\(.ipv4)\"
        user: \($user)
        keyPath: \($key)
      hooks:
        apply:
          before:
            - apt-get update
            - DEBIAN_FRONTEND=noninteractive apt-get install -y open-iscsi
            - systemctl enable --now iscsid"'

  cat <<YAML
  k0s:
    version: v1.31.2+k0s.0
    config:
      apiVersion: k0s.k0sproject.io/v1beta1
      kind: ClusterConfig
      metadata:
        name: k0s
      spec:
        api:
          externalAddress: "${FIRST_CONTROLLER}"
          sans:
            - "${FIRST_CONTROLLER}"
        network:
          provider: custom
          kubeProxy:
            disabled: true
YAML
} > "${OUT}"

echo ">> wrote ${OUT}" >&2
