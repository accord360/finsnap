apiVersion: kustomize.config.k8s.io/v1beta1
kind: Kustomization
namespace: ${K8S_NAMESPACE}
resources:
  - namespace.yaml
  - configmap.yaml
  - secret.yaml
  - postgres.yaml
  - api.yaml
  - web.yaml
${IMAGE_PULL_SECRET_RESOURCE}
${INGRESS_RESOURCE}

images:
  - name: finsnap-api
    newName: ${API_IMAGE_NAME}
    newTag: ${API_IMAGE_TAG}
  - name: finsnap-web
    newName: ${WEB_IMAGE_NAME}
    newTag: ${WEB_IMAGE_TAG}
  - name: postgres
    newName: ${POSTGRES_IMAGE_NAME}
    newTag: ${POSTGRES_IMAGE_TAG}

replicas:
  - name: finsnap-api
    count: ${API_REPLICAS}
  - name: finsnap-web
    count: ${WEB_REPLICAS}

patches:
  - target:
      kind: Namespace
      name: finsnap
    patch: |-
      - op: replace
        path: /metadata/name
        value: ${K8S_NAMESPACE}
  - target:
      kind: StatefulSet
      name: finsnap-postgres
    patch: |-
      - op: replace
        path: /spec/volumeClaimTemplates/0/spec/resources/requests/storage
        value: ${POSTGRES_STORAGE_SIZE}
      - op: replace
        path: /spec/template/spec/containers/0/imagePullPolicy
        value: ${IMAGE_PULL_POLICY}
  - target:
      kind: Deployment
      name: finsnap-api
    patch: |-
      - op: replace
        path: /spec/template/spec/containers/0/imagePullPolicy
        value: ${IMAGE_PULL_POLICY}
      - op: replace
        path: /spec/template/spec/initContainers/0/imagePullPolicy
        value: ${IMAGE_PULL_POLICY}
  - target:
      kind: Deployment
      name: finsnap-web
    patch: |-
      - op: replace
        path: /spec/template/spec/containers/0/imagePullPolicy
        value: ${IMAGE_PULL_POLICY}
${IMAGE_PULL_SECRET_PATCHES}
