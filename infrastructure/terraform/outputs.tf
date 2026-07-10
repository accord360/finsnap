output "nodes" {
  description = "The node fleet with assigned IPs and cluster roles."
  value       = local.nodes
}

output "node_ips" {
  description = "Flat list of node IPv4 addresses."
  value       = [for n in local.nodes : n.ipv4]
}

output "controller_ips" {
  description = "IPv4 addresses of the k0s controllers."
  value       = [for n in local.nodes : n.ipv4 if startswith(n.role, "controller")]
}

output "first_controller_ip" {
  description = "IP Cilium's k8sServiceHost / the kube API endpoint points at."
  value       = local.first_controller_ip
}

output "k0sctl_path" {
  description = "Path to the rendered k0sctl.yaml."
  value       = local_file.k0sctl.filename
}

output "api_fqdn" {
  description = "DNS name for the API endpoint, if DNS was created."
  value       = var.create_dns ? "${var.dns_subdomain}.${var.dns_zone}" : null
}
