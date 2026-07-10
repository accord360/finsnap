# Bootstrap (Cilium + ArgoCD) vars — PRODUCTION
environment = "prod"

# k8s_service_host = "1.2.3.4"   # filled from infra output by the Makefile

git_repo_url        = "https://github.com/you/platform-independent-infra"
git_target_revision = "main" # prod tracks main
argocd_apps_path    = "infrastructure/k8s/argocd/apps"
