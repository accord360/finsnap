output "fqdn" {
  description = "Fully-qualified API endpoint name."
  value       = "${var.dns_subdomain}.${var.dns_zone}"
}

output "app_fqdn" {
  description = "Fully-qualified app ingress name (empty when no app record)."
  value       = var.create_app_record ? trimprefix("${var.app_subdomain}.${var.dns_zone}", ".") : ""
}
