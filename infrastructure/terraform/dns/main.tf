# Optional DNS. Publishes an A record per node under the API subdomain, so
# `k0s-api.<zone>` round-robins across controllers — handy as a stable-ish API
# endpoint before you have a real VIP/load balancer.
resource "ovh_domain_zone_record" "api" {
  count     = length(var.node_ips)
  zone      = var.dns_zone
  subdomain = var.dns_subdomain
  fieldtype = "A"
  ttl       = 60
  target    = var.node_ips[count.index]
}
