# Optional DNS. Publishes an A record per node under the API subdomain, so
# `k0s-api.<zone>` round-robins across controllers — handy as a stable-ish API
# endpoint before you have a real VIP/load balancer.
resource "ovh_domain_zone_record" "api" {
  count     = var.create_api_record ? length(var.node_ips) : 0
  zone      = var.dns_zone
  subdomain = var.dns_subdomain
  fieldtype = "A"
  ttl       = 60
  target    = var.node_ips[count.index]
}

# App ingress record: <app_subdomain>.<zone> -> the node(s) running
# ingress-nginx (hostNetwork on 80/443). Round-robins across nodes. Use an
# empty app_subdomain for the zone apex (prod: awwwkshay.com).
resource "ovh_domain_zone_record" "app" {
  count     = var.create_app_record ? length(var.node_ips) : 0
  zone      = var.dns_zone
  subdomain = var.app_subdomain
  fieldtype = "A"
  ttl       = 60
  target    = var.node_ips[count.index]
}
