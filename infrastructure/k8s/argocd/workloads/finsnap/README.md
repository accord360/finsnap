# finsnap workloads (ArgoCD-managed)

Self-contained kustomize app that ArgoCD deploys into the `finsnap` namespace:
Postgres, the API, and the web frontend. The `finsnap` ArgoCD Application
(`../../apps/finsnap.yaml`) points here with automated sync (prune + selfHeal).

## How deploys happen (GitOps)

1. CI builds and pushes `ghcr.io/awwwkshay/finsnap-{api,web}` tagged with an
   immutable tag (git SHA, or the git tag on a tag push).
2. CI runs `kustomize edit set image` on `kustomization.yaml` to pin those tags
   and commits the change back to `main`.
3. ArgoCD notices the commit, detects drift, and rolls out the new images.

Never pin the images to `latest` by hand — the git diff is the deploy signal,
so the tags must be immutable.

## Secrets are NOT committed here

Two resources must exist in the `finsnap` namespace, created out-of-band (or via
sealed-secrets / external-secrets later). ArgoCD does not manage or prune them:

- **`finsnap-secrets`** (Opaque) — `POSTGRES_PASSWORD`, `DATABASE_URL`,
  `JWT_SECRET`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_DESKTOP_CLIENT_SECRET`,
  `FACEBOOK_APP_SECRET`, `SMTP_USERNAME`, `SMTP_PASSWORD`.
- **`ghcr-pull-secret`** (kubernetes.io/dockerconfigjson) — pull creds for the
  private GHCR packages, referenced by the api/web `imagePullSecrets`.

`infrastructure/k8s/render.sh` already renders both from `.env.k8s.local`. To
seed them once from that render:

```sh
kubectl create namespace finsnap --dry-run=client -o yaml | kubectl apply -f -
kubectl -n finsnap apply -f infrastructure/k8s/rendered/secret.yaml
kubectl -n finsnap apply -f infrastructure/k8s/rendered/registry-secret.yaml
```

Non-secret runtime config lives in `configmap.yaml`, which IS committed. Review
`CORS_ALLOWED_ORIGINS` and `OTLP_ENDPOINT` before a real deploy.
