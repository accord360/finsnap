output "fqdn" {
  description = "Fully-qualified API endpoint name."
  value       = "${var.dns_subdomain}.${var.dns_zone}"
}
