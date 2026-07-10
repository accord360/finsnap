# Cilium: the CNI k0s deliberately did NOT install (network.provider: custom).
# Installing this flips the nodes from NotReady -> Ready and enables
# kube-proxy-replacement + WireGuard node-to-node encryption over public IPs.
resource "helm_release" "cilium" {
  name       = "cilium"
  repository = "https://helm.cilium.io"
  chart      = "cilium"
  version    = var.cilium_chart_version
  namespace  = "kube-system"

  # Static knobs live in helm-values/cilium-values.yaml; the API endpoint is
  # environment-specific so it's injected here from the infra outputs.
  values = [file(pathexpand(var.cilium_values_path))]

  set {
    name  = "k8sServiceHost"
    value = var.k8s_service_host
  }
  set {
    name  = "k8sServicePort"
    value = var.k8s_service_port
  }

  # Cilium is foundational — give it room to come up before anything else.
  timeout = 600
  wait    = true
}
