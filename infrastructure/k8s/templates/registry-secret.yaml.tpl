apiVersion: v1
kind: Secret
metadata:
  name: ${IMAGE_PULL_SECRET_NAME}
  namespace: ${K8S_NAMESPACE}
type: kubernetes.io/dockerconfigjson
stringData:
  .dockerconfigjson: |
    {
      "auths": {
        "${GHCR_REGISTRY}": {
          "username": "${GHCR_USERNAME}",
          "password": "${GHCR_TOKEN}",
          "auth": "${GHCR_AUTH}"
        }
      }
    }
