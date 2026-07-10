# Development Runbook

This is the exact setup flow for a developer deploying this repo to OVHcloud.

The repo is pinned to:

- OVH VPS datacenter: `GRA`
- Terraform state: OVH Object Storage in `gra`
- Secrets: OVH Secrets Manager
- No AWS account, provider, or infrastructure

## 1. Install Tools

On macOS, install the required tools through the platform driver:

```bash
./scripts/platform.py prepare --macos
```

The command checks `PATH` first and uses Homebrew only for missing tools:

```text
terraform
kubectl
helm
jq
k0sctl
```

The command also verifies the installed tools. If Homebrew prints warnings about
unrelated taps, those are from your local Homebrew configuration, not this repo.

You can verify manually with:

```bash
terraform version
k0sctl version
kubectl version --client
helm version
jq --version
```

Terraform `>= 1.6` is expected.

## 2. Create OVH Secrets

In OVH Secrets Manager, create these secrets:

```text
platform/shared/ovh_application_key
platform/shared/ovh_application_secret
platform/shared/ovh_consumer_key
platform/shared/ovh_s3_access_key
platform/shared/ovh_s3_secret_key
```

Their values are:

```text
ovh_application_key      OVH API application key
ovh_application_secret   OVH API application secret
ovh_consumer_key         OVH API consumer key
ovh_s3_access_key        OVH Object Storage S3-compatible access key
ovh_s3_secret_key        OVH Object Storage S3-compatible secret key
```

The OVH API credentials authenticate the `ovh` Terraform provider. The Object
Storage credentials authenticate Terraform's remote state backend.

Get the S3 credentials from the OVH Manager:

```text
Public Cloud
-> select the project
-> Object Storage
-> S3 users / Users / Credentials
-> create or select a user
-> generate S3-compatible credentials
```

Copy the generated access key into `TF_VAR_ovh_s3_access_key` and the generated
secret key into `TF_VAR_ovh_s3_secret_key`. The secret key is usually shown only
once, so store it in OVH Secrets Manager immediately.

## 3. Export Secrets Locally

Before running Terraform, materialize the OVH Secrets Manager values into your
shell.

Create a local ignored file:

```bash
cat > .env.ovh <<'EOF'
export TF_VAR_ovh_application_key="REPLACE_ME"
export TF_VAR_ovh_application_secret="REPLACE_ME"
export TF_VAR_ovh_consumer_key="REPLACE_ME"
export TF_VAR_ovh_s3_access_key="REPLACE_ME"
export TF_VAR_ovh_s3_secret_key="REPLACE_ME"
EOF

chmod 600 .env.ovh
```

`scripts/platform.py` reads `.env.ovh` automatically. Load it manually only if
you are running raw Terraform commands:

```bash
set -a
source .env.ovh
set +a
```

Check that the variables are present without printing the secret values:

```bash
test -n "$TF_VAR_ovh_application_key"
test -n "$TF_VAR_ovh_application_secret"
test -n "$TF_VAR_ovh_consumer_key"
test -n "$TF_VAR_ovh_s3_access_key"
test -n "$TF_VAR_ovh_s3_secret_key"
```

Also make sure none of them still contain the template placeholder:

```bash
! grep -q REPLACE_ME .env.ovh
```

Do not run `terraform init` or `./scripts/platform.py plan` until all five
checks pass. The `TF_VAR_ovh_s3_*` values are required before Terraform can
initialize the OVH Object Storage backend.

Do not commit `.env.ovh`. `.env.*` is gitignored.

## 4. Check Repo Variables

Review the target environment file:

```bash
sed -n '1,120p' terraform/environments/dev.tfvars
```

For a first deployment, use `dev`.

Check or update:

```hcl
vps_plan_code = "vps-2027-model2"
node_count    = 1
create_dns    = false
```

The current OVH Terraform provider cannot order new VPS plans. Create/order the
VPS in OVH first, then put the resulting service names into the environment
file:

```hcl
vps_service_names = [
  "vps-xxxxxxxx.vps.ovh.ca",
]

vps_ipv4_addresses = [
  "213.32.67.240",
]
```

For `dev`, provide one service name and one IPv4 address. For `qa` and `prod`,
provide three of each unless you also change `node_count`.

Do not add `vps_datacenter` to environment tfvars. It is centrally pinned to
`GRA` in `terraform/variables.tf`.

Check the backend bucket:

```bash
sed -n '1,80p' terraform/environments/backend.hcl
```

The backend should stay on OVH GRA:

```hcl
bucket = "tfstate-k0s-ovh"
region = "gra"

endpoints = {
  s3 = "https://s3.gra.io.cloud.ovh.net"
}
```

Change only `bucket` if your OVH Object Storage bucket has a different name.

## 5. Recommended: Use The Platform Driver

The driver handles Terraform backend init, state keys, and temporary backend
credentials for you.

The state keys are remote object names in the OVH Object Storage bucket, not
local folders in this repo. For example, `infra/dev.tfstate` means the object
key `infra/dev.tfstate` inside the bucket configured in
`terraform/environments/backend.hcl`.

Plan infra:

```bash
./scripts/platform.py plan --phase infra --env dev
```

Apply infra:

```bash
./scripts/platform.py infra --env dev
```

Create the k0s cluster:

```bash
./scripts/platform.py cluster --env dev
```

Plan platform bootstrap:

```bash
./scripts/platform.py plan --phase platform --env dev
```

Apply platform bootstrap:

```bash
./scripts/platform.py platform --env dev
```

Or run the full flow:

```bash
./scripts/platform.py up --env dev
```

## 6. Manual Terraform: Init, Plan, Apply Infra

Use this path when debugging or when you want to see every Terraform command.

Create a temporary backend credentials file:

```bash
cat > /tmp/ovh-backend-secrets.hcl <<EOF
access_key = "$TF_VAR_ovh_s3_access_key"
secret_key = "$TF_VAR_ovh_s3_secret_key"
EOF

chmod 600 /tmp/ovh-backend-secrets.hcl
```

Initialize the infra root for `dev`:

```bash
terraform -chdir=terraform init -reconfigure \
  -backend-config=environments/backend.hcl \
  -backend-config=key=infra/dev.tfstate \
  -backend-config=/tmp/ovh-backend-secrets.hcl
```

`infra/dev.tfstate` is a remote Object Storage key. You do not need an `infra/`
directory locally.

Plan infra:

```bash
terraform -chdir=terraform plan \
  -var-file=environments/dev.tfvars \
  -var=k0sctl_output_path=../k0sctl/k0sctl.dev.yaml
```

Apply infra:

```bash
terraform -chdir=terraform apply \
  -var-file=environments/dev.tfvars \
  -var=k0sctl_output_path=../k0sctl/k0sctl.dev.yaml
```

Terraform will order real paid OVH VPS instances. Review the plan before
confirming apply.

## 7. Build The Cluster

After infra apply renders `k0sctl/k0sctl.dev.yaml`, run:

```bash
k0sctl apply --config k0sctl/k0sctl.dev.yaml
k0sctl kubeconfig --config k0sctl/k0sctl.dev.yaml > kubeconfig.dev
chmod 600 kubeconfig.dev
```

Nodes may be `NotReady` at this stage. That is expected until Cilium is
installed by the platform bootstrap step.

## 8. Manual Terraform: Init, Plan, Apply Platform

Initialize the bootstrap Terraform root:

```bash
terraform -chdir=terraform/bootstrap init -reconfigure \
  -backend-config=../environments/backend.hcl \
  -backend-config=key=bootstrap/dev.tfstate \
  -backend-config=/tmp/ovh-backend-secrets.hcl
```

Read the first controller IP from infra state:

```bash
K8S_SERVICE_HOST="$(terraform -chdir=terraform output -raw first_controller_ip)"
```

Plan platform:

```bash
terraform -chdir=terraform/bootstrap plan \
  -var-file=../environments/bootstrap.dev.tfvars \
  -var=kubeconfig_path=../../kubeconfig.dev \
  -var=k8s_service_host="$K8S_SERVICE_HOST"
```

Apply platform:

```bash
terraform -chdir=terraform/bootstrap apply \
  -var-file=../environments/bootstrap.dev.tfvars \
  -var=kubeconfig_path=../../kubeconfig.dev \
  -var=k8s_service_host="$K8S_SERVICE_HOST"
```

Clean up the temporary backend credentials file after init/apply work is done:

```bash
rm -f /tmp/ovh-backend-secrets.hcl
```

## 9. First Platform Apply Caveat

On a brand-new cluster, the ArgoCD `Application` CRD may not exist until the
ArgoCD Helm release is installed. If the platform apply fails at the root app,
install ArgoCD first:

```bash
terraform -chdir=terraform/bootstrap apply \
  -target=helm_release.argocd \
  -var-file=../environments/bootstrap.dev.tfvars \
  -var=kubeconfig_path=../../kubeconfig.dev \
  -var=k8s_service_host="$K8S_SERVICE_HOST"
```

Then run the full platform apply again:

```bash
./scripts/platform.py platform --env dev
```

## 10. Verify

Use the generated kubeconfig:

```bash
export KUBECONFIG="$PWD/kubeconfig.dev"
```

Check nodes:

```bash
kubectl get nodes
```

Check Cilium and ArgoCD:

```bash
kubectl -n kube-system get pods
kubectl -n argocd get pods
kubectl -n argocd get applications
```

Expected:

- nodes become `Ready` after Cilium installs
- Cilium pods run in `kube-system`
- ArgoCD pods run in `argocd`
- ArgoCD syncs apps from `infrastructure/k8s/argocd/apps`

## 11. QA And Prod

After `dev` works, repeat the same flow with `qa` or `prod`:

```bash
./scripts/platform.py plan --phase infra --env qa
./scripts/platform.py up --env qa
```

```bash
./scripts/platform.py plan --phase infra --env prod
./scripts/platform.py up --env prod
```

The remote state object keys are separate per environment:

```text
infra/dev.tfstate
infra/qa.tfstate
infra/prod.tfstate
bootstrap/dev.tfstate
bootstrap/qa.tfstate
bootstrap/prod.tfstate
```

## 12. Safety Checklist

Before every apply:

- Secrets are loaded from OVH Secrets Manager into local environment variables.
- `terraform/environments/backend.hcl` points to OVH Object Storage in `gra`.
- The selected `*.tfvars` file has the right node count and DNS settings.
- The plan shows only expected OVH resources.
- No AWS provider, AWS backend config, or AWS credential variables are used.
- You already created/ordered the OVH VPS services and copied their service names
  into `vps_service_names`.
