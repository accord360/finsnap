# Infra Repo Plan — k0s + Cilium on OVH Cheap VPS

Provider-agnostic, everything-as-code Kubernetes platform. This repo provisions
cheap OVH VPS, bootstraps a k0s cluster with Cilium, and hands the platform layer
(Longhorn, ArgoCD, Rancher, apps) over to GitOps.

## 1. Goals & principles

- **Not locked in.** k0s installs on stock Ubuntu, so nothing here depends on a
  provider supporting a custom OS image. Swapping OVH for another provider means
  changing one Terraform module, not the stack.
- **Everything as code.** Terraform for infra, k0sctl for the cluster, ArgoCD for
  everything above the cluster. No click-ops in the critical path.
- **GitOps as the portability layer.** The cluster is disposable; the Git repo is
  the source of truth. Rebuild a cluster anywhere and point ArgoCD at the same repo.

## 2. Target topology

- **3 nodes**, each ~4 vCPU / 8 GB (see `cost.md` for sizing rationale — Rancher +
  Longhorn are the drivers).
- Start with **1 controller + 2 workers**; move to **3 controllers (HA)** later for
  etcd quorum. Note: with only 2 workers, Longhorn runs 2 replicas; go to 3
  worker-capable nodes for the default 3-replica storage.
- **Cilium WireGuard** for node-to-node encryption. This is deliberate: OVH VPS
  private-network (vRack) support is tier-dependent, so we encrypt over public IPs
  and don't depend on a private network existing at all. Verify vRack if you want
  it, but the design does not require it.

## 3. Bootstrap sequence (the spine of the whole repo)

```
Terraform apply
  └─ orders OVH VPS (ovh_vps)  ──►  firewall + DNS  ──►  outputs node IPs
        │
        ▼
gen k0sctl.yaml from TF outputs
  └─ k0sctl apply  ──►  k0s cluster up (CNI=custom, kube-proxy disabled)
        │  (nodes NotReady, CoreDNS pending — EXPECTED until Cilium)
        ▼
Terraform (bootstrap module) OR helmfile
  └─ install Cilium (kube-proxy-replacement, WireGuard on)  ──►  install ArgoCD
        │
        ▼
ArgoCD root "app-of-apps" reconciles from Git:
        Longhorn ─ cert-manager ─ Rancher ─ (your apps)
        │
        ▼
Rancher imports the cluster as the dashboard
```

Terraform's job **ends** at "working cluster + Cilium + ArgoCD". Everything after
that is Git-driven so it's reproducible and portable.

## 4. Repo structure

```
infra/
├── README.md                     # how to run, prerequisites
├── PLAN.md                       # this file
├── cost.md                       # OVH VPS cost breakdown
├── Makefile                      # wraps the sequence: make infra / cluster / platform
│
├── terraform/
│   ├── versions.tf               # required_providers: ovh, helm, kubernetes, local
│   ├── providers.tf              # provider config (OVH API creds, kube from k0s)
│   ├── variables.tf
│   ├── outputs.tf                # node IPs, kubeconfig path
│   ├── terraform.tfvars.example
│   ├── backend.tf                # TF state -> OVH Object Storage (S3-compatible)
│   │
│   ├── nodes/                    # MODULE: the VPS fleet
│   │   ├── main.tf               # ovh_vps resources (order-based, see §6)
│   │   ├── ips.tf                # data.ovh_vps to fetch assigned IPs
│   │   ├── variables.tf
│   │   └── outputs.tf            # list of {name, ipv4, role}
│   │
│   ├── dns/                      # MODULE: ovh_domain_zone_record (optional)
│   │
│   └── bootstrap/                # MODULE: runs AFTER k0s is up
│       ├── cilium.tf             # helm_release cilium (values in cilium-values.yaml)
│       ├── argocd.tf             # helm_release argo-cd
│       └── root_app.tf           # kubernetes_manifest: ArgoCD root app-of-apps
│
├── k0sctl/
│   ├── k0sctl.yaml.tmpl          # templated host list; CNI=custom, kube-proxy off
│   └── gen.sh                    # renders template from terraform output -json
│
├── helm-values/
│   └── cilium-values.yaml        # kubeProxyReplacement, encryption.wireguard, etc.
│
└── k8s/
    └── argocd/
        ├── root-app.yaml         # the app-of-apps entrypoint
        └── apps/
            ├── longhorn.yaml
            ├── cert-manager.yaml
            ├── rancher.yaml
            └── workloads.yaml    # your actual apps (or a separate repo)
```

## 5. Phased implementation

**Phase 0 — Prerequisites**
- OVH API credentials (application key/secret/consumer key) or OAuth2 service account.
- Tools: `terraform`/`tofu`, `k0sctl`, `kubectl`, `helm`, `cilium` CLI (optional).
- Create an OVH Object Storage bucket for Terraform state (`backend.tf`).
- Discover the VPS `plan_code`s you want via the OVH Catalog API (see §6).

**Phase 1 — Infrastructure (`terraform/nodes`, `terraform/dns`)**
- `ovh_vps` × N with Ubuntu 24.04, SSH key injected.
- DNS records pointing at the node IPs (optional but handy for the API endpoint).
- Output the node IPs for k0sctl.
- Bake `open-iscsi` into first-boot (cloud-init / post-provision) for Longhorn.

**Phase 2 — Cluster (`k0sctl/`)**
- `gen.sh` renders `k0sctl.yaml` from `terraform output -json`.
- `k0sctl apply` installs k0s with `network.provider: custom` and kube-proxy disabled.
- `k0sctl kubeconfig > kubeconfig` — cluster reachable, nodes NotReady (expected).

**Phase 3 — Platform bootstrap (`terraform/bootstrap`)**
- Cilium via Helm: `kubeProxyReplacement=true`, `encryption.enabled=true`,
  `encryption.type=wireguard`, `k8sServiceHost/Port` set. Nodes go Ready.
- ArgoCD via Helm.
- Apply the ArgoCD **root app-of-apps** — from here Git drives everything.

**Phase 4 — Applications (`infrastructure/k8s/argocd/apps/`)**
- Longhorn (read its Cilium-specific notes; needs `open-iscsi` from Phase 1).
- cert-manager (+ Let's Encrypt issuer).
- Rancher (imports this cluster; ~4 GB, factored into node sizing).
- Your workloads.

## 6. Key decisions & caveats

- **`ovh_vps` is order-based and a bit rough.** It places a real paid order, takes
  several minutes, and occasionally needs a `terraform untaint` + `refresh` on
  first apply. `plan_code`s (e.g. `vps-2025-model1`) are not in the UI — pull them
  from the OVH Catalog API. The resource does **not** return the IP; use the
  `ovh_vps` data source to fetch it. Budget for this friction; it's the price of
  keeping the cheap VPS product in Terraform.
- **No private network assumed.** Cilium WireGuard encrypts node-to-node over
  public IPs, so the cluster works whether or not the VPS tier supports vRack, and
  it keeps the design portable to any provider. (If your tier *does* support vRack,
  you can add it and disable WireGuard — but don't run unencrypted over public IPs.)
- **No cloud LoadBalancer / CCM** on the VPS line. Use MetalLB or Cilium's
  LB-IPAM (in-cluster, free) for `LoadBalancer` Services.
- **Longhorn needs `open-iscsi` on every node.** Install it in Phase 1 before the
  node joins, and read Longhorn's Cilium notes (kube-proxy-replacement interacts
  with how Longhorn reaches its own services).
- **Rancher imports, does not provision.** It's the provider-agnostic dashboard.
  Runs in-cluster to start; give it a small dedicated home if you grow to many
  clusters. (Omni is not an option here — it's Talos-only.)
- **State & secrets.** TF state in OVH Object Storage (S3-compatible backend).
  Runtime credentials should be stored in OVH Secrets Manager and exported into
  the shell before running the platform driver.
  Keep cluster secrets in Git safely with sealed-secrets or SOPS; never commit the
  OVH API keys or the kubeconfig.

## 7. How to run (target UX)

```bash
make infra       # terraform apply on nodes + dns
make cluster     # gen k0sctl.yaml, k0sctl apply, write kubeconfig
make platform    # terraform apply on bootstrap (Cilium + ArgoCD + root app)
# ArgoCD takes it from here; watch it sync Longhorn/cert-manager/Rancher/apps
```

## 8. Representative snippets

`terraform/nodes/main.tf` (order-based VPS):
```hcl
resource "ovh_vps" "node" {
  count        = var.node_count
  display_name = "k0s-node-${count.index}"
  plan {
    duration      = "P1M"
    plan_code     = var.vps_plan_code          # e.g. "vps-2025-model1" (4vCPU/8GB)
    pricing_mode  = "default"
    configuration { label = "vps_datacenter" value = "GRA" }           # Gravelines, FR
    configuration { label = "vps_os"         value = "Ubuntu 24.04" }
  }
  public_ssh_key = file(var.ssh_public_key_path)
}

data "ovh_vps" "info" {
  count        = var.node_count
  service_name = ovh_vps.node[count.index].service_name
}
```

`k0sctl/k0sctl.yaml.tmpl` (custom CNI, kube-proxy off):
```yaml
apiVersion: k0sctl.k0sproject.io/v1beta1
kind: Cluster
spec:
  hosts:
%{ for h in nodes ~}
    - ssh: { address: "${h.ipv4}", user: root, keyPath: ~/.ssh/id_ed25519 }
      role: ${h.role}                      # controller | controller+worker | worker
%{ endfor ~}
  k0s:
    config:
      spec:
        network:
          provider: custom                 # k0s lays down NO CNI -> Cilium owns it
          kubeProxy: { disabled: true }    # Cilium kube-proxy replacement
```

`helm-values/cilium-values.yaml` (the important knobs):
```yaml
kubeProxyReplacement: true
k8sServiceHost: <controller-ip-or-vip>
k8sServicePort: 6443
encryption:
  enabled: true
  type: wireguard                          # node-to-node mesh over public IPs
l2announcements: { enabled: true }         # or use MetalLB for LoadBalancer svcs
```

`infrastructure/k8s/argocd/root-app.yaml` (app-of-apps):
```yaml
apiVersion: argoproj.io/v1alpha1
kind: Application
metadata: { name: root, namespace: argocd }
spec:
  project: default
  source: { repoURL: <this-repo>, path: infrastructure/k8s/argocd/apps, targetRevision: main }
  destination: { server: https://kubernetes.default.svc, namespace: argocd }
  syncPolicy: { automated: { prune: true, selfHeal: true } }
```

---
_Prices and plan codes move (2026 OVH repricing). Confirm current `plan_code`s and
specs via the OVH Catalog API / configurator before applying. See `cost.md`._
