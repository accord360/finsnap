# Shared S3 backend settings for OVH Object Storage. No secrets and no `key`
# here: scripts/platform.py passes the per-environment state `key` on `init`,
# and reads your OVH Object Storage S3 credentials from
# TF_VAR_ovh_s3_access_key / TF_VAR_ovh_s3_secret_key.
bucket   = "tfstate-k0s-ovh"
region   = "gra"

endpoints = {
  s3 = "https://s3.gra.io.cloud.ovh.net"
}
