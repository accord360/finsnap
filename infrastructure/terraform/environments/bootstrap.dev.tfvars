# Bootstrap (Cilium + ArgoCD) vars — DEVELOPMENT
environment = "dev"

# k8s_service_host is env-specific (the controller IP). The Makefile fills it
# from the infra output automatically; override here only if pinning manually.
# k8s_service_host = "1.2.3.4"

git_repo_url        = "https://github.com/you/platform-independent-infra"
git_target_revision = "develop" # dev tracks the develop branch
argocd_apps_path    = "infrastructure/k8s/argocd/apps"
