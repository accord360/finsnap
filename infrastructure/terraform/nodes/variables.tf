variable "node_count" {
  description = "Number of VPS to order."
  type        = number
}

variable "name_prefix" {
  description = "Prefix for VPS display names."
  type        = string
  default     = "k0s-node"
}

variable "vps_service_names" {
  description = "Existing OVH VPS service names, in node order."
  type        = list(string)
}

variable "vps_ipv4_addresses" {
  description = "IPv4 addresses for the existing OVH VPS services, in node order."
  type        = list(string)
}

variable "vps_datacenter" {
  description = "VPS datacenter label. This module is pinned to GRA."
  type        = string

  validation {
    condition     = var.vps_datacenter == "GRA"
    error_message = "Only the OVH GRA datacenter is supported by this module."
  }
}

variable "vps_os" {
  description = "OS image label."
  type        = string
  default     = "Ubuntu 24.04"
}

variable "vps_duration" {
  description = "Order billing duration (ISO-8601)."
  type        = string
  default     = "P1M"
}

variable "vps_pricing_mode" {
  description = "OVH pricing mode."
  type        = string
  default     = "default"
}

variable "ssh_public_key_path" {
  description = "Path to the SSH public key injected into each VPS."
  type        = string
}
