# platform-independent-infra

Provider-agnostic, everything-as-code Kubernetes platform on cheap OVH VPS.
Terraform reads an existing OVH VPS fleet by service name, `k0sctl` brings up a
**k0s** cluster with a **custom CNI (Cilium, kube-proxy-replacement,
WireGuard)**, and Terraform's bootstrap step installs **Cilium + ArgoCD**. From
there **GitOps drives everything** (Longhorn, cert-manager, Rancher, your apps).

See [PLAN.md](PLAN.md) for the design and [COST.md](COST.md) for sizing/cost.

## Why this shape

- **Not locked in.** k0s runs on stock Ubuntu, so nothing depends on a provider
  shipping a custom OS image. Swapping OVH means changing one Terraform module.
- **GitOps is the portability layer.** The cluster is disposable; the Git repo is
  the source of truth. Rebuild anywhere and point ArgoCD at the same repo.

## Prerequisites

- Tools: `terraform` (>= 1.6) or `tofu`, `k0sctl`, `kubectl`, `helm`, `jq`,
  and optionally the `cilium` CLI.
- OVH API credentials (application key/secret/consumer key). Create them on the
  token page for your account's entity — `.ca` accounts (incl. India/Asia):
  <https://ca.api.ovh.com/createToken/> and set `ovh_endpoint = "ovh-ca"`.
  Europe accounts use <https://api.ovh.com/createToken/> and `ovh-eu`.
- An OVH Object Storage bucket + S3 credentials for Terraform state.
- OVH Secrets Manager enabled for the account. Store the runtime credentials
  there, then export them into your shell before running the driver.
- Existing OVH VPS services in GRA. The current OVH Terraform provider does not
  order VPS plans directly; put the service names in `vps_service_names`.
- The VPS `plan_code` you want when ordering those VPS manually, from the OVH
  Catalog API:
  ```bash
  curl "https://ca.api.ovh.com/1.0/order/catalog/public/vps?ovhSubsidiary=IN" | jq
  ```

### Secrets (OVH Secrets Manager, never committed)

Put these values in OVH Secrets Manager. Use the manager/API/CLI to materialize
them into your shell before running `scripts/platform.py`:

```bash
# OVH API (read by the ovh Terraform provider)
export TF_VAR_ovh_application_key="..."
export TF_VAR_ovh_application_secret="..."
export TF_VAR_ovh_consumer_key="..."

# OVH Object Storage S3 creds (for Terraform state)
export TF_VAR_ovh_s3_access_key="..."
export TF_VAR_ovh_s3_secret_key="..."
```

All five are OVH credentials. Terraform state lives in OVH Object Storage over
the `s3.gra.io.cloud.ovh.net` endpoint. `scripts/platform.py` passes the Object
Storage credentials to `terraform init` through a short-lived 0600 backend config
file under the OS temp directory and deletes it immediately after init.

Recommended OVH Secrets Manager names:

```text
platform/shared/ovh_application_key
platform/shared/ovh_application_secret
platform/shared/ovh_consumer_key
platform/shared/ovh_s3_access_key
platform/shared/ovh_s3_secret_key
```

## Environments (dev / qa / prod)

Every command takes `--env dev|qa|prod` (default `dev`). Each environment is
fully isolated:

| Concern | How it's separated |
|---------|--------------------|
| Variables | `terraform/environments/<env>.tfvars` (infra) and `bootstrap.<env>.tfvars` |
| Terraform state | distinct S3 keys: `infra/<env>.tfstate`, `bootstrap/<env>.tfstate` |
| VPS naming | nodes are named `k0s-<env>-N` |
| kubeconfig | `kubeconfig.<env>` |
| Cluster config | `k0sctl/k0sctl.<env>.yaml` |
| Git branch ArgoCD tracks | dev→`develop`, qa→`release/qa`, prod→`main` |

Secrets are **not** in the per-env tfvars — those files are safe to commit. All
secrets come from the environment variables above.

- `dev` — single fat node, cheapest, validates the whole build (COST.md Scenario A).
- `qa` — 3-node cluster, production-shaped.
- `prod` — 3-node cluster; bump `controller_count` to 3 for HA when justified.

Edit `terraform/environments/*.tfvars` (plan code, DNS zone, etc.) and
`terraform/environments/backend.hcl` (your OVH Object Storage bucket) before
running. The VPS datacenter is pinned centrally to `GRA` in
`terraform/variables.tf`; environment files do not override it.

## How to run

Everything is driven by `scripts/platform.py` (Python 3, stdlib only):

```bash
./scripts/platform.py infra    --env dev   # apply nodes + dns; render k0sctl.dev.yaml
./scripts/platform.py cluster  --env dev   # k0sctl apply; write kubeconfig.dev
./scripts/platform.py platform --env dev   # bootstrap Cilium + ArgoCD + root app
# ...ArgoCD now syncs Longhorn / cert-manager / Rancher / your apps

# or all three in order:
./scripts/platform.py up --env dev
```

Between `cluster` and `platform` the nodes are **NotReady** and CoreDNS is
**Pending** — that's expected until Cilium is installed.

```bash
./scripts/platform.py plan --phase infra    --env dev   # dry run
./scripts/platform.py plan --phase platform --env dev
./scripts/platform.py destroy --env dev                 # platform then infra
./scripts/platform.py clean                             # remove kubeconfigs + k0sctl.*
```

Run `./scripts/platform.py --help` for the full command list.

### First apply (ArgoCD root app)

On a brand-new cluster the ArgoCD `Application` CRD doesn't exist until the
ArgoCD Helm release installs, and `kubernetes_manifest` reads that CRD at plan
time. So the very first `platform` run on a fresh cluster may need two steps:

```bash
terraform -chdir=terraform/bootstrap apply \
  -target=helm_release.argocd \
  -var-file=../environments/bootstrap.dev.tfvars \
  -var="kubeconfig_path=../../kubeconfig.dev" \
  -var="k8s_service_host=$(terraform -chdir=terraform output -raw first_controller_ip)"
./scripts/platform.py platform --env dev
```

Subsequent runs are a single `./scripts/platform.py platform --env dev`.

## Repo layout

```
scripts/platform.py         # the driver (infra / cluster / platform / up / destroy)
terraform/
├── versions.tf providers.tf variables.tf outputs.tf main.tf backend.tf
├── environments/           # per-env tfvars + shared backend.hcl  <-- dev/qa/prod
├── nodes/                  # module: reads the existing ovh_vps fleet
├── dns/                    # module: optional ovh_domain_zone_record
└── bootstrap/              # SEPARATE root: Cilium + ArgoCD + root app-of-apps
k0sctl/
├── k0sctl.yaml.tmpl        # host list template (rendered by terraform)
└── gen.sh                  # standalone re-render from `terraform output -json`
helm-values/cilium-values.yaml
k8s/argocd/
├── root-app.yaml           # app-of-apps entrypoint (committed copy)
└── apps/                   # longhorn, cert-manager, rancher, workloads
```

## Notes & caveats

- **`ovh_vps` reads existing services.** Order/create VPS instances in OVH first,
  then put their service names in `terraform/environments/<env>.tfvars`.
- **No private network assumed.** Cilium WireGuard encrypts node-to-node over
  public IPs, so this works regardless of vRack support.
- **No cloud LoadBalancer.** Cilium L2 announcements / LB-IPAM (or MetalLB)
  provide `LoadBalancer` Services in-cluster, for free.
- **Longhorn needs `open-iscsi`** on every node — installed by a k0sctl pre-apply
  hook. With 2 workers Longhorn runs 2 replicas; go to 3 for the default 3.
- **Rancher is the ~4 GB node-size driver.** Drop it (manage with `kubectl`/k9s)
  to run 4 GB nodes and roughly halve the bill.
- **Secrets:** OVH keys and kubeconfigs are gitignored; use sealed-secrets or
  SOPS for in-cluster secrets. Prices/plan codes move — confirm before applying.
