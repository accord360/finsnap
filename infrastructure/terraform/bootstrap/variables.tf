variable "environment" {
  description = "Environment name (dev | qa | prod). Used for labels."
  type        = string
  default     = "dev"
}

variable "kubeconfig_path" {
  description = "Path to the kubeconfig written by `k0sctl kubeconfig`."
  type        = string
  default     = "../../kubeconfig"
}

variable "k8s_service_host" {
  description = <<-EOT
    IP/hostname of the kube API server, wired into Cilium's kubeProxyReplacement
    (k8sServiceHost). Use the first controller IP from the infra outputs:
      terraform -chdir=.. output -raw first_controller_ip
  EOT
  type        = string
}

variable "k8s_service_port" {
  description = "kube API server port."
  type        = number
  default     = 6443
}

variable "cilium_chart_version" {
  description = "Cilium Helm chart version."
  type        = string
  default     = "1.16.5"
}

variable "cilium_values_path" {
  description = "Path to the Cilium Helm values file."
  type        = string
  default     = "../../helm-values/cilium-values.yaml"
}

variable "argocd_chart_version" {
  description = "argo-cd Helm chart version."
  type        = string
  default     = "7.7.7"
}

variable "git_repo_url" {
  description = "Git repo URL the ArgoCD root app-of-apps reconciles from."
  type        = string
}

variable "git_target_revision" {
  description = "Git branch/tag/ref ArgoCD tracks."
  type        = string
  default     = "main"
}

variable "argocd_apps_path" {
  description = "Path within the repo holding the child Application manifests."
  type        = string
  default     = "infrastructure/k8s/argocd/apps"
}

variable "ovh_s3_access_key" {
  description = "OVH Object Storage S3-compatible access key used by the Terraform state backend."
  type        = string
  default     = ""
  sensitive   = true
}

variable "ovh_s3_secret_key" {
  description = "OVH Object Storage S3-compatible secret key used by the Terraform state backend."
  type        = string
  default     = ""
  sensitive   = true
}
