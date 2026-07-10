output "argocd_namespace" {
  description = "Namespace ArgoCD runs in."
  value       = kubernetes_namespace.argocd.metadata[0].name
}

output "argocd_admin_password_hint" {
  description = "How to fetch the initial ArgoCD admin password."
  value       = "kubectl -n argocd get secret argocd-initial-admin-secret -o jsonpath='{.data.password}' | base64 -d"
}

output "root_app" {
  description = "Name of the app-of-apps Application."
  value       = kubernetes_manifest.root_app.manifest.metadata.name
}
