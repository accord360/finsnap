output "nodes" {
  description = "Ordered list of existing OVH VPS nodes with display name and assigned IPv4."
  value = [
    for i in range(var.node_count) : {
      name         = data.ovh_vps.info[i].displayname
      service_name = data.ovh_vps.info[i].service_name
      ipv4         = var.vps_ipv4_addresses[i]
    }
  ]
}
