# Cost — k0s cluster on OVH cheap VPS

> ✅ **Updated with live prices** from the OVH India "VPS for developers" page
> (July 2026). Figures are **INR ex-GST** (add 18% GST for the billed total);
> EUR shown as a secondary reference at ~₹90/€. Plan codes are the current
> `vps-2027-model*` series. Prices are still volatile through 2026–2027 (RAM
> market) — confirm live specs/`plan_code`s via the OVH Catalog API
> (`/order/catalog/public/vps?ovhSubsidiary=IN`) before ordering.
>
> **Region note:** OVH VPS has **no India datacenter yet**, so this deploys to
> **Europe (Gravelines, `GRA`)**. That removes the India-region advantage the
> original plan leaned on — see §5.

## 1. What the stack needs (why nodes are ~8 GB)

| Component | Rough footprint | Notes |
|-----------|-----------------|-------|
| k0s control plane (etcd + API) | ~2 GB / 2 vCPU | Light; k0s is minimal |
| Cilium (per node) | ~few hundred MB | eBPF, efficient |
| Longhorn (per node) | ~1 GB + disk | Wants ≥3 nodes for 3-replica storage |
| ArgoCD | ~1–2 GB | Across its controllers |
| **Rancher** | **~4 GB / 2 vCPU** | **The single biggest driver of node size** |
| Your apps | varies | The point of the cluster |

**Takeaway:** base stack is ~8–10 GB before your apps. A **4 vCPU / 8 GB node
(VPS-2)** is the practical minimum with Rancher + Longhorn; it runs, but it's
tight. **VPS-3 (6 vCPU / 12 GB)** is only ~₹350/mo more per node and gives real
headroom. If you drop in-cluster Rancher (use `kubectl`/k9s), a **VPS-1 (4 GB)**
node becomes viable and roughly halves the bill.

## 2. OVH VPS price anchors (India subsidiary, ex-GST, July 2026)

| Tier | Plan code | vCPU | RAM | NVMe | Bandwidth | ₹/mo (ex-GST) | ≈ €/mo | ₹/mo incl. 18% GST |
|------|-----------|------|-----|------|-----------|---------------|--------|--------------------|
| VPS-1 | `vps-2027-model1` | 2 | 4 GB | 40 GB | 500 Mbps | **₹420** | ~€4.7 | ~₹496 |
| **VPS-2** ⭐ | `vps-2027-model2` | 4 | 8 GB | 75 GB | 1 Gbps | **₹810** | ~€9.0 | ~₹956 |
| VPS-3 | `vps-2027-model3` | 6 | 12 GB | 100 GB | 2 Gbps | **₹1,160** | ~€12.9 | ~₹1,369 |
| VPS-4 | `vps-2027-model4` | 8 | 24 GB | 200 GB | 3 Gbps | **₹2,240** | ~€24.9 | ~₹2,643 |

⭐ **VPS-2 is the recommended node** (the repo's default `vps_plan_code`).

**Included at no extra cost:** 1× IPv4 + IPv6 per VPS, **unlimited traffic**,
free daily backups (previous 24 h), **free installation**, anti-DDoS.

> These matched the marketing "From" price at time of writing; the renewal rate
> can differ. Confirm the committed price in the configurator before ordering.

## 3. Cost scenarios (ex-GST; add 18% for billed total)

### A. Learning / single fat node (not HA)
One VPS-2 (4 vCPU / 8 GB) running everything combined — the `dev` environment.
- **₹810/mo** (~₹956 incl. GST, ~€9). Bump to VPS-3 (₹1,160) if Rancher +
  Longhorn feel cramped.
- Single point of failure. Fine to validate the whole build.

### B. Recommended — 3-node cluster
Three VPS-2 (1 controller + 2 workers, or 3 combined) — `qa` / `prod`.
- **3 × ₹810 = ₹2,430/mo** (~₹2,868 incl. GST, ~€27).
- Comfy variant: **3 × VPS-3 = ₹3,480/mo** (~€39) for 12 GB nodes.
- IPv4 + unlimited traffic included, so no add-on lines for those.
- This is the target — and it came in **~half** the original ₹4,500–5,000 estimate.

### C. HA control plane (later)
3 controllers (etcd quorum) + 2–3 workers = 5–6 VPS.
- **5–6 × ₹810 ≈ ₹4,050–4,860/mo** (~€45–54). Skip until an app justifies it.

## 4. Add-ons & their cost

| Item | Cost | Needed? |
|------|------|---------|
| IPv4 / IPv6 | **included** (1 each per VPS) | — |
| Bandwidth / traffic | **included (unlimited)** | — |
| Daily backup (24 h) | **included** | — |
| Installation | **included (free)** | — |
| Extra disk for Longhorn | ~per-GB add-on | Optional — only if boot NVMe is tight |
| LoadBalancer | **₹0** with MetalLB / Cilium LB-IPAM in-cluster | Recommended (free) |
| Rancher | **₹0 software**, but costs RAM → drives node size | Optional |
| Terraform state (OVH Object Storage) | a few ₹/month | Recommended |

## 5. Provider comparison (context, 3× 4 vCPU/8 GB cluster)

| Provider / path | ~/month (3 nodes) | Region used | Notes |
|-----------------|-------------------|-------------|-------|
| **OVH VPS (this plan)** | **₹2,430 (~€27)** | 🇪🇺 Gravelines FR | Cheapest OVH, order-based TF, unlimited traffic |
| OVH Public Cloud instances | ~€96 | EU | Cleaner TF (OpenStack), needed for Talos |
| Hetzner Cloud (CX33) | ~€20 | EU | Cheapest overall; also EU |

> ⚠️ **The India-region edge is gone** (no OVH VPS in India yet — we're in
> Europe). At ~€27 OVH VPS is now only marginally pricier than Hetzner (~€20)
> for a comparable EU cluster. OVH still wins on **unlimited traffic**, **free
> daily backups**, and **your existing OVH account/billing** — but if none of
> those matter to you, Hetzner is worth a look now that both are EU-hosted.
> Latency FR→India is ~120–150 ms: fine for control plane + dashboards, not for
> latency-sensitive user traffic.

## 6. Ways to spend less

- **Drop in-cluster Rancher** → VPS-1 (4 GB, ₹420) nodes become viable → ~halves
  the bill. Manage with `kubectl`/k9s; add Rancher later only for the dashboard.
- **Commit 12 / 24 months** — OVH VPS offers longer-term billing at reduced rates.
- **Start with Scenario A** (one node, ₹810/mo) to validate everything, then scale.
- **Watch the boot disk** — 75 GB NVMe (VPS-2) covers OS + modest Longhorn
  volumes; only pay for extra disk when you store real data.
- **New-customer credit** — OVH's Public Cloud trial voucher may offset early
  costs while you validate (check current eligibility for the VPS line).

## 7. Bottom line

- **Plan for ~₹2,430/mo ex-GST (~₹2,870 incl. GST, ~€27)** for a real 3-node
  hobby cluster on OVH VPS-2 — about **half** the original estimate.
- **₹810/mo** (~₹956 incl. GST) to learn on a single node first.
- Unlimited traffic + free daily backups + your existing OVH account are the
  reasons to stay on OVH; the India-region advantage no longer applies (EU only).

---
_All figures are estimates for planning. Confirm live prices/specs on the OVH
configurator and `plan_code`s via the OVH Catalog API. Prices are volatile
through 2026–2027 due to the RAM market._
