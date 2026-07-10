# The current OVH Terraform provider can read existing VPS services but cannot
# order new VPS plans. Order the VPS in OVH first, then pass their service names
# through var.vps_service_names.
data "ovh_vps" "info" {
  count        = var.node_count
  service_name = var.vps_service_names[count.index]
}
