# ---------------------------------------------------------------------------
# Environment
# ---------------------------------------------------------------------------
variable "environment" {
  description = "Deployment environment. Drives resource naming and tags."
  type        = string
  default     = "dev"

  validation {
    condition     = contains(["dev", "qa", "prod"], var.environment)
    error_message = "environment must be one of: dev, qa, prod."
  }
}

# ---------------------------------------------------------------------------
# OVH API auth
# ---------------------------------------------------------------------------
variable "ovh_endpoint" {
  description = <<-EOT
    OVH API endpoint, determined by which OVH legal entity your account belongs
    to (NOT where your resources live). Accounts on manager.ca.ovhcloud.com —
    including India/Asia customers served by the Canadian entity — use "ovh-ca".
    Europe accounts (manager.ovh.com) use "ovh-eu".
  EOT
  type        = string
  default     = "ovh-ca"
}

variable "ovh_application_key" {
  description = "OVH API application key."
  type        = string
  sensitive   = true
}

variable "ovh_application_secret" {
  description = "OVH API application secret."
  type        = string
  sensitive   = true
}

variable "ovh_consumer_key" {
  description = "OVH API consumer key."
  type        = string
  sensitive   = true
}

# ---------------------------------------------------------------------------
# VPS fleet
# ---------------------------------------------------------------------------
variable "node_count" {
  description = "Total number of VPS nodes to order."
  type        = number
  default     = 3
}

variable "controller_count" {
  description = <<-EOT
    How many of the nodes act as k0s controllers. Start with 1 (single
    controller + workers). Move to 3 for an HA etcd quorum. Must be odd and
    <= node_count.
  EOT
  type        = number
  default     = 1

  validation {
    condition     = var.controller_count >= 1 && var.controller_count <= var.node_count
    error_message = "controller_count must be between 1 and node_count."
  }
}

variable "controllers_run_workloads" {
  description = <<-EOT
    If true, controllers also carry workloads (role controller+worker). Handy
    on a tiny fleet so Longhorn gets more replica homes. If false, controllers
    are dedicated (role controller).
  EOT
  type        = bool
  default     = true
}

variable "vps_plan_code" {
  description = <<-EOT
    OVH VPS plan code, e.g. "vps-2027-model2" (VPS-2, 4 vCPU / 8 GB). These are
    NOT in the UI — pull the live code from the OVH Catalog API:
      GET /order/catalog/public/vps?ovhSubsidiary=IN
    The current OVH Terraform provider cannot order VPS plans directly; use this
    value when ordering the VPS manually, then put the resulting service names in
    vps_service_names.
  EOT
  type        = string
}

variable "vps_service_names" {
  description = "Existing OVH VPS service names, in node order. The OVH provider reads these services; it does not order them."
  type        = list(string)
  default     = []

  validation {
    condition     = length(var.vps_service_names) == var.node_count
    error_message = "vps_service_names must contain exactly node_count existing OVH VPS service names."
  }
}

variable "vps_ipv4_addresses" {
  description = "IPv4 addresses for the existing OVH VPS services, in the same order as vps_service_names."
  type        = list(string)
  default     = []

  validation {
    condition     = length(var.vps_ipv4_addresses) == var.node_count
    error_message = "vps_ipv4_addresses must contain exactly node_count IPv4 addresses."
  }
}

variable "vps_datacenter" {
  description = "OVH VPS datacenter label. This repo is pinned to GRA (Gravelines, FR)."
  type        = string
  default     = "GRA"

  validation {
    condition     = var.vps_datacenter == "GRA"
    error_message = "Only the OVH GRA datacenter is supported by this repo."
  }
}

variable "vps_os" {
  description = "OS image label for the VPS order."
  type        = string
  default     = "Ubuntu 24.04"
}

variable "vps_duration" {
  description = "Billing duration for the order (ISO-8601). P1M = monthly."
  type        = string
  default     = "P1M"
}

variable "vps_pricing_mode" {
  description = "OVH pricing mode for the plan (e.g. \"default\")."
  type        = string
  default     = "default"
}

variable "name_prefix" {
  description = "Prefix for VPS display names."
  type        = string
  default     = "k0s-node"
}

# ---------------------------------------------------------------------------
# SSH
# ---------------------------------------------------------------------------
variable "ssh_public_key_path" {
  description = "Path to the SSH public key injected into each VPS."
  type        = string
  default     = "~/.ssh/id_ed25519.pub"
}

variable "ssh_private_key_path" {
  description = "Path to the matching private key (written into k0sctl.yaml)."
  type        = string
  default     = "~/.ssh/id_ed25519"
}

variable "ssh_user" {
  description = "SSH user k0sctl connects as."
  type        = string
  default     = "root"
}

# ---------------------------------------------------------------------------
# DNS (optional)
# ---------------------------------------------------------------------------
variable "create_dns" {
  description = "Create OVH DNS records pointing at the nodes."
  type        = bool
  default     = false
}

variable "dns_zone" {
  description = "OVH-managed DNS zone (e.g. \"example.com\"). Required if create_dns."
  type        = string
  default     = ""
}

variable "dns_subdomain" {
  description = "Record name for the cluster API endpoint (e.g. \"k0s-api\")."
  type        = string
  default     = "k0s-api"
}

variable "app_subdomain" {
  description = "Subdomain for the app ingress A record (e.g. \"dev\", \"qa\"). Empty for the zone apex (prod)."
  type        = string
  default     = ""
}

variable "create_app_record" {
  description = "Publish A record(s) for the app ingress (app_subdomain -> node IPs). Independent of create_dns."
  type        = bool
  default     = false
}

# ---------------------------------------------------------------------------
# k0sctl rendering
# ---------------------------------------------------------------------------
variable "k0sctl_output_path" {
  description = "Where the rendered k0sctl.yaml is written."
  type        = string
  default     = "../k0sctl/k0sctl.yaml"
}

# ---------------------------------------------------------------------------
# OVH Object Storage state backend credentials
# ---------------------------------------------------------------------------
variable "ovh_s3_access_key" {
  description = "OVH Object Storage S3-compatible access key used by the Terraform state backend."
  type        = string
  default     = ""
  sensitive   = true
}

variable "ovh_s3_secret_key" {
  description = "OVH Object Storage S3-compatible secret key used by the Terraform state backend."
  type        = string
  default     = ""
  sensitive   = true
}
