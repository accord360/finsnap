# Terraform state in OVH Object Storage (S3-compatible).
#
# OVH Object Storage speaks the S3 API, so we use the built-in "s3" backend with
# cloud-provider-specific checks disabled. Fill these in per-environment with
# `-backend-config` or a `backend.hcl` file rather than committing secrets.
#
#   terraform init -backend-config=backend.hcl
#
# backend.hcl (gitignored) example:
#   bucket   = "tfstate-k0s-ovh"
#   key      = "infra/terraform.tfstate"
#   region   = "gra"                       # your OVH Object Storage region
#   endpoints = { s3 = "https://s3.gra.io.cloud.ovh.net" }
#   access_key = "..."                     # OVH Object Storage S3 credentials
#   secret_key = "..."
#
# Comment this block out to use local state while you experiment.
terraform {
  backend "s3" {
    # Everything is supplied via -backend-config; these skips make the built-in
    # S3 backend work against OVH Object Storage.
    skip_credentials_validation = true
    skip_requesting_account_id  = true
    skip_metadata_api_check     = true
    skip_region_validation      = true
    use_path_style              = true
  }
}
