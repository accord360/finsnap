# finsnap Kubernetes manifests

One self-contained kustomize tree, consumed two ways:

- **Local dev (Tilt)** → `overlays/local`
- **Cluster (ArgoCD)** → `overlays/cluster`

The tree is the source of truth. `sync-to-infra.sh` copies `base/`, `overlays/`,
and this README into `awwwkshay-infra/k8s/argocd/workloads/finsnap/`, where ArgoCD
deploys `overlays/cluster`. Only the portable deployment context is copied. The
script itself and the root `Tiltfile` are not copied; Tilt builds images from app
source, which only exists here and cannot run in the infra repo.

```text
../Tiltfile      # repo root: local dev, builds images + deploys k8s/overlays/local
k8s/
  base/          # environment-agnostic: namespace, config, CNPG cluster, api, web, ingress
  overlays/
    local/       # Tilt: CNPG on local-path, dummy Secret, finsnap.localhost, no backups
    cluster/     # ArgoCD: longhorn-db (Retain), CNPG S3 backups, TLS/cert-manager
  sync-to-infra.sh
```

## Database & the four protection layers

Postgres runs under **CloudNativePG** in both environments, so DB wiring is identical
(the API reads `DATABASE_URL` from the CNPG-managed `finsnap-postgres-app` Secret).
The cluster overlay adds the protection the local one doesn't need:

1. **Volume replication** — `longhorn-db` StorageClass (`reclaimPolicy: Retain`).
2. **Snapshots** — Longhorn hourly RecurringJob (infra `workloads/longhorn-config`).
3. **Off-cluster backups** — Longhorn daily backup → OVH object storage.
4. **PITR** — CNPG continuous WAL + base backups → OVH object storage + nightly
   `ScheduledBackup`.

Layers 2–3 are platform-level and live in the infra repo, not here.

## Local dev

```sh
# one-time: local cluster + ingress-nginx (kind shown)
kind create cluster
kubectl apply -f https://raw.githubusercontent.com/kubernetes/ingress-nginx/main/deploy/static/provider/kind/deploy.yaml

tilt up          # from the repo root
```

Tilt installs the CNPG operator, builds the api/web images, and deploys
`overlays/local`. App at http://finsnap.localhost/ (or the port-forwards:
api :3001, web :3000). Schema is applied by the API on boot (`sqlx::migrate!`).

## Ship to the cluster

```sh
./sync-to-infra.sh            # rsync into awwwkshay-infra; then open a PR to the env branch
```

The cluster prerequisites (CNPG operator, Longhorn config, the OVH backup bucket,
and Terraform-seeded backup Secrets) live in / are documented by the infra repo.
The platform workflow seeds app runtime and GHCR pull Secrets directly from the
selected GitHub Environment without storing their values in Git or Terraform
state.

## Adding another app

Same recipe: `example1-mono/k8s/{base,overlays}` → `awwwkshay-infra/k8s/argocd/
workloads/example1`, plus an `apps/example1.yaml` Application pointing at
`overlays/cluster`.
