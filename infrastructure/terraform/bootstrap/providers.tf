# Both providers talk to the freshly-built k0s cluster via the kubeconfig that
# `k0sctl kubeconfig` wrote. The cluster must be reachable when you apply here.
provider "helm" {
  kubernetes {
    config_path = pathexpand(var.kubeconfig_path)
  }
}

provider "kubernetes" {
  config_path = pathexpand(var.kubeconfig_path)
}
