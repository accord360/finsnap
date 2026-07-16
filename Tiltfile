# Tiltfile — local k8s dev for finsnap. Deploys the SAME kustomize base that ArgoCD
# uses in-cluster, through the `local` overlay (CNPG without S3 backups, default
# local-path storage, a dummy Secret, finsnap.localhost). App images are built from
# this repo and hot-reloaded.
#
# Prereqs: a local cluster (kind / minikube / k3d / Docker Desktop) with an
# ingress-nginx controller. For kind:
#   kubectl apply -f https://raw.githubusercontent.com/kubernetes/ingress-nginx/main/deploy/static/provider/kind/deploy.yaml
#
# Run from the repo root:  tilt up
#
# This file is app-repo-only — it never reaches ArgoCD (the infra sync copies only
# k8s/base + k8s/overlays).

# --- Local secrets ---------------------------------------------------------------
# Keep real local credentials in the gitignored .env.k8s.local. The committed
# secrets.local.yaml remains a safe fallback so a fresh checkout still boots.
def read_dotenv(path):
    values = {}
    contents = str(read_file(path, default=''))
    for raw_line in contents.split('\n'):
        line = raw_line.strip()
        if not line or line.startswith('#'):
            continue
        parts = line.split('=', 1)
        if len(parts) != 2 or not parts[0].strip():
            fail('invalid line in %s: expected KEY=VALUE' % path)
        values[parts[0].strip()] = parts[1].strip()
    return values

local_secret = read_yaml('k8s/overlays/local/secrets.local.yaml')
local_secret_values = read_dotenv('.env.k8s.local')
for key, value in local_secret_values.items():
    if key not in local_secret['stringData']:
        fail('unknown key %s in .env.k8s.local; add it to secrets.local.yaml first' % key)
    local_secret['stringData'][key] = value

# Public OAuth identifiers are deployment config, not secrets. Read the same
# ConfigMap used by the API so the web bundle and API cannot drift locally.
app_config = read_yaml('k8s/base/configmap.yaml')['data']

# --- CloudNativePG operator (the local overlay's Cluster CR needs it) -------------
# Install/wait during Tiltfile evaluation so Tilt can discover the CNPG Cluster CRD
# before k8s_yaml(kustomize(...)) is loaded.
local('''
helm repo add cnpg-charts https://cloudnative-pg.github.io/charts >/dev/null 2>&1 || true
helm repo update cnpg-charts >/dev/null
helm upgrade --install --create-namespace --version 0.22.1 \
  --namespace cnpg-system cnpg-operator cnpg-charts/cloudnative-pg
kubectl wait --for=condition=Established --timeout=120s crd/clusters.postgresql.cnpg.io
kubectl -n cnpg-system rollout status deployment/cnpg-operator --timeout=120s
kubectl -n cnpg-system wait --for=condition=Ready pod -l app.kubernetes.io/name=cloudnative-pg --timeout=120s
until [ "$(kubectl -n cnpg-system get endpoints cnpg-webhook-service -o jsonpath='{.subsets[0].addresses[0].ip}' 2>/dev/null)" ]; do
  sleep 1
done
''')

# --- Build the images that k8s/base/kustomization.yaml references ----------------
# Context is the repo root; the Dockerfiles COPY apps/ and packages/ from there.
docker_build(
    'ghcr.io/awwwkshay/finsnap-api',
    context='.',
    dockerfile='apps/finsnap-api/Dockerfile.api',
)
docker_build(
    'ghcr.io/awwwkshay/finsnap-web',
    context='.',
    dockerfile='apps/finsnap-ui/Dockerfile.web',
    # These public values are baked into the SPA at build time.
    build_args={
        'FINSNAP_API_BASE': 'http://localhost:3001',
        'GOOGLE_CLIENT_ID': app_config['GOOGLE_CLIENT_ID'],
        'GOOGLE_DESKTOP_CLIENT_ID': app_config['GOOGLE_DESKTOP_CLIENT_ID'],
        'FACEBOOK_APP_ID': app_config['FACEBOOK_APP_ID'],
    },
)

# --- Deploy the local overlay (same base as the cluster) -------------------------
# Replace the committed placeholder Secret in the rendered overlay with the
# locally populated copy above. Filtering avoids registering the same object twice.
_, local_manifests = filter_yaml(
    kustomize('k8s/overlays/local'),
    name='^finsnap-secrets$',
    namespace='^finsnap$',
    kind='^Secret$',
)
k8s_yaml(local_manifests)
k8s_yaml(encode_yaml(local_secret))

# --- Ordering + local access -----------------------------------------------------
# The API pod waits on CNPG's finsnap-postgres-app secret. Port-forwards give
# direct access without depending on the ingress.
k8s_resource(
    'finsnap-api',
    objects=['finsnap-secrets:secret'],
    port_forwards=['3001:3001'],
)
k8s_resource('finsnap-web', port_forwards=['3000:80'], resource_deps=['finsnap-api'])
