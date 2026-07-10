locals {
  # Role assignment: first `controller_count` nodes are controllers, the rest
  # are workers. Controllers carry workloads too unless dedicated.
  controller_role = var.controllers_run_workloads ? "controller+worker" : "controller"

  roles = [
    for i in range(var.node_count) :
    i < var.controller_count ? local.controller_role : "worker"
  ]

  # Combine module output (name + ipv4, ordered by index) with the roles above.
  nodes = [
    for i, node in module.nodes.nodes : {
      name = node.name
      ipv4 = node.ipv4
      role = local.roles[i]
    }
  ]

  # The k0s API endpoint Cilium's kubeProxyReplacement talks to: first controller.
  first_controller_ip = local.nodes[0].ipv4
}

module "nodes" {
  source = "./nodes"

  node_count          = var.node_count
  name_prefix         = "${var.name_prefix}-${var.environment}"
  vps_service_names   = var.vps_service_names
  vps_ipv4_addresses  = var.vps_ipv4_addresses
  vps_datacenter      = var.vps_datacenter
  vps_os              = var.vps_os
  vps_duration        = var.vps_duration
  vps_pricing_mode    = var.vps_pricing_mode
  ssh_public_key_path = var.ssh_public_key_path
}

module "dns" {
  source = "./dns"
  count  = (var.create_dns || var.create_app_record) ? 1 : 0

  dns_zone          = var.dns_zone
  dns_subdomain     = var.dns_subdomain
  node_ips          = [for n in local.nodes : n.ipv4]
  create_api_record = var.create_dns
  app_subdomain     = var.app_subdomain
  create_app_record = var.create_app_record
}

# Render k0sctl.yaml from the node list. This is the hand-off from Terraform to
# the cluster layer — "everything as code", no manual editing of the host list.
resource "local_file" "k0sctl" {
  filename        = var.k0sctl_output_path
  file_permission = "0644"

  content = templatefile("${path.module}/../k0sctl/k0sctl.yaml.tmpl", {
    nodes                = local.nodes
    ssh_user             = var.ssh_user
    ssh_private_key_path = var.ssh_private_key_path
    first_controller_ip  = local.first_controller_ip
  })
}
