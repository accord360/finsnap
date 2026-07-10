# Infra vars — DEVELOPMENT
# Smallest/cheapest footprint: validate the whole build on one fat node
# (COST.md Scenario A). Secrets come from TF_VAR_* env vars, not this file.
environment = "dev"

node_count                = 1
controller_count          = 1
controllers_run_workloads = true

vps_plan_code = "vps-2027-model2" # VPS-2: 4 vCPU / 8 GB (~₹810/mo ex-GST)
vps_os        = "Ubuntu 26.04"

# Existing OVH VPS service names, in node order. The OVH Terraform provider
# reads VPS services; it does not order new VPS plans.
vps_service_names = [
  "vps-2a6dd411.vps.ovh.net",
]

vps_ipv4_addresses = [
  "213.32.67.240",
]

name_prefix          = "k0s"
ssh_public_key_path  = "/Users/akshaypc/.ssh/id_ed25519.pub"
ssh_private_key_path = "/Users/akshaypc/.ssh/id_ed25519"
ssh_user             = "ubuntu"

create_dns    = false
dns_zone      = "awwwkshay.com"
dns_subdomain = "k0s-api"

# Publish dev.awwwkshay.com -> the dev node IP(s), for the app ingress.
create_app_record = true
app_subdomain     = "dev"
