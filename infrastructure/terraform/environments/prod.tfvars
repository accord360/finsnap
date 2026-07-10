# Infra vars — PRODUCTION
# Target 3-node cluster (COST.md Scenario B, ~€50/mo). Move controller_count to
# 3 for an HA etcd quorum once an app justifies it (Scenario C).
environment = "prod"

node_count                = 3
controller_count          = 1 # -> 3 for HA (also raises node_count to 5-6)
controllers_run_workloads = true

vps_plan_code = "vps-2027-model2" # VPS-2: 4 vCPU / 8 GB (~₹810/mo ex-GST)
vps_os        = "Ubuntu 24.04"

vps_service_names = [
  # "vps-xxxxxxxx.vps.ovh.ca",
  # "vps-yyyyyyyy.vps.ovh.ca",
  # "vps-zzzzzzzz.vps.ovh.ca",
]

vps_ipv4_addresses = [
  # "1.2.3.4",
  # "1.2.3.5",
  # "1.2.3.6",
]

name_prefix          = "k0s"
ssh_public_key_path  = "~/.ssh/id_ed25519.pub"
ssh_private_key_path = "~/.ssh/id_ed25519"

create_dns    = true
dns_zone      = "example.com"
dns_subdomain = "k0s-api"
