# Bootstrap (Cilium + ArgoCD) vars — QA
environment = "qa"

# k8s_service_host = "1.2.3.4"   # filled from infra output by the Makefile

git_repo_url        = "https://github.com/you/platform-independent-infra"
git_target_revision = "release/qa" # qa tracks the release/qa branch
argocd_apps_path    = "infrastructure/k8s/argocd/apps"
