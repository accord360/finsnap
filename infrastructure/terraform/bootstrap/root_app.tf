# The ArgoCD "app-of-apps" entrypoint. Applying this hands control to Git:
# ArgoCD reconciles every child Application under infrastructure/k8s/argocd/apps (Longhorn,
# cert-manager, Rancher, your workloads) from the repo below.
#
# NOTE: kubernetes_manifest reads the Application CRD at PLAN time, and that CRD
# only exists after the ArgoCD Helm release installs. On a clean cluster the very
# first run therefore needs the CRD in place first:
#     terraform apply -target=helm_release.argocd
#     terraform apply
# After that, single `terraform apply` runs are fine. (See README "First apply".)
resource "kubernetes_manifest" "root_app" {
  depends_on = [helm_release.argocd]

  manifest = {
    apiVersion = "argoproj.io/v1alpha1"
    kind       = "Application"
    metadata = {
      name      = "root"
      namespace = kubernetes_namespace.argocd.metadata[0].name
      labels = {
        "environment" = var.environment
      }
    }
    spec = {
      project = "default"
      source = {
        repoURL        = var.git_repo_url
        path           = var.argocd_apps_path
        targetRevision = var.git_target_revision
      }
      destination = {
        server    = "https://kubernetes.default.svc"
        namespace = "argocd"
      }
      syncPolicy = {
        automated = {
          prune    = true
          selfHeal = true
        }
        syncOptions = ["CreateNamespace=true"]
      }
    }
  }
}
