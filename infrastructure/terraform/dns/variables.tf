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

variable "create_api_record" {
  description = "Publish the cluster API A record(s) (dns_subdomain -> node IPs)."
  type        = bool
  default     = true
}

variable "app_subdomain" {
  description = "Subdomain for the app ingress A record (e.g. \"dev\", \"qa\"). Use \"\" for the zone apex (prod)."
  type        = string
  default     = ""
}

variable "create_app_record" {
  description = "Publish A record(s) for the app ingress (app_subdomain -> node IPs)."
  type        = bool
  default     = false
}
