# OVH API credentials. Create an application key/secret/consumer key at
# https://ca.api.ovh.com/createToken/ (.ca accounts) or https://api.ovh.com/createToken/
# (EU accounts), or use an OAuth2 service account. Pass them
# via TF_VAR_* env vars or terraform.tfvars — never commit them.
provider "ovh" {
  endpoint           = var.ovh_endpoint
  application_key    = var.ovh_application_key
  application_secret = var.ovh_application_secret
  consumer_key       = var.ovh_consumer_key
}
