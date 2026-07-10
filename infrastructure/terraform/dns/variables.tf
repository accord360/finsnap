variable "dns_zone" {
  description = "OVH-managed DNS zone (e.g. example.com)."
  type        = string
}

variable "dns_subdomain" {
  description = "Record name for the API endpoint (e.g. k0s-api)."
  type        = string
}

variable "node_ips" {
  description = "Node IPv4 addresses to publish A records for."
  type        = list(string)
}
