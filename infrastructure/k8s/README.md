# FinSnap Kubernetes Manifests

This directory contains environment-independent Kubernetes manifests for:

- FinSnap API
- FinSnap web app
- Postgres

The workload YAML is reusable. Environment-specific values are supplied through
environment variables and rendered into `configmap.yaml`, `secret.yaml`, image
tags, replica counts, storage size, namespace, and optional ingress.

## 1. Configure Environment

```bash
cp infrastructure/k8s/env.example infrastructure/k8s/.env.k8s.local
```

Edit `infrastructure/k8s/.env.k8s.local`, then load it:

```bash
set -a
source infrastructure/k8s/.env.k8s.local
set +a
```

Important values:

- `K8S_NAMESPACE`
- `API_IMAGE`
- `WEB_IMAGE`
- `POSTGRES_IMAGE`
- `CORS_ALLOWED_ORIGINS`
- `DATABASE_URL`
- `JWT_SECRET`
- OAuth and SMTP values for your environment

Generate a real JWT secret with:

```bash
openssl rand -hex 32
```

## 2. Build Images

For a local cluster that can see your Docker daemon:

```bash
docker build -f apps/finsnap-api/Dockerfile.api -t "$API_IMAGE" .
docker build -f apps/finsnap-ui/Dockerfile.web -t "$WEB_IMAGE" \
  --build-arg FINSNAP_API_BASE="$FINSNAP_API_BASE" \
  --build-arg GOOGLE_DESKTOP_CLIENT_ID="$GOOGLE_DESKTOP_CLIENT_ID" \
  --build-arg FACEBOOK_APP_ID="$FACEBOOK_APP_ID" .
```

For a real cluster, push the images and set `API_IMAGE` / `WEB_IMAGE` to the
registry tags, for example:

```bash
API_IMAGE=ghcr.io/awwwkshay/finsnap-api:latest
WEB_IMAGE=ghcr.io/awwwkshay/finsnap-web:latest
```

Images are published by `.github/workflows/cd.yml` on pushes to `main`,
`develop`, version tags, or manual workflow dispatch.

To push manually from your machine:

```bash
echo "$GHCR_TOKEN" | docker login ghcr.io -u awwwkshay --password-stdin
FINSNAP_API_BASE=https://api.example.com infrastructure/scripts/push-ghcr-images.sh
```

GHCR packages may be private by default. For Kubernetes pulls, either make the
packages public in GitHub Packages or create an image pull secret in the target
namespace and attach it to the deployments.

To have the renderer create and attach that pull secret, set:

```bash
ENABLE_IMAGE_PULL_SECRET=true
IMAGE_PULL_SECRET_NAME=ghcr-pull-secret
GHCR_USERNAME=awwwkshay
GHCR_TOKEN=${GHCR_TOKEN:-}
```

Export `GHCR_TOKEN` before rendering or running Tilt:

```bash
export GHCR_TOKEN=<github-token-with-read-packages>
```

Keep the token in your shell, CI secret store, or secret manager. Do not commit
it. The registry defaults to `ghcr.io` for every environment.

## 3. Render

```bash
bash infrastructure/k8s/render.sh
```

By default this writes rendered manifests to:

```text
infrastructure/k8s/rendered
```

To render elsewhere:

```bash
bash infrastructure/k8s/render.sh /tmp/finsnap-k8s
```

## 4. Apply

```bash
kubectl apply -k infrastructure/k8s/rendered
```

## 5. Run With Tilt

Tilt is the easiest way to test these manifests locally. It renders the K8s
files, applies the stack, streams logs, and sets up port-forwards. By default it
uses the GHCR images from `API_IMAGE` and `WEB_IMAGE`; it does not build local
images.

Make sure a local Kubernetes cluster is running first, for example Docker
Desktop Kubernetes or minikube:

```bash
kubectl config current-context
kubectl get nodes
```

Then from the repo root:

```bash
export GHCR_TOKEN=<github-token-with-read-packages>
tilt up --context docker-desktop
```

If `kubectl config current-context` prints a different context, use that value
instead. For example, minikube usually uses `tilt up --context minikube`.

Tilt will expose:

- web: `http://localhost:3000`
- API: `http://localhost:3001`
- Postgres: `localhost:5432`

Stop and remove Tilt-managed resources with:

```bash
tilt down
```

To opt back into local image builds for development, set this in
`infrastructure/k8s/.env.k8s.local`:

```bash
TILT_BUILD_IMAGES=true
```

## 6. Access Locally Without Tilt

```bash
kubectl -n "$K8S_NAMESPACE" port-forward svc/finsnap-api 3001:3001
kubectl -n "$K8S_NAMESPACE" port-forward svc/finsnap-web 3000:80
```

Then open `http://localhost:3000`.

For ingress deployments, leave `FINSNAP_API_BASE` empty so the browser derives
the API URL from the current origin, e.g. `https://dev.awwwkshay.com/finsnap/api`.
Set `FINSNAP_API_BASE` only for non-ingress/native-style builds that must call a
separate API origin.

## Optional Ingress

Set these variables before rendering:

```bash
ENABLE_INGRESS=true
INGRESS_CLASS_NAME=nginx
WEB_HOST=finsnap.example.com
API_HOST=api.finsnap.example.com
```

Then render and apply again. The generated ingress maps:

- `WEB_HOST` -> `finsnap-web`
- `API_HOST` -> `finsnap-api`
