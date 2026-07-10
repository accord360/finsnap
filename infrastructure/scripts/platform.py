#!/usr/bin/env python3
"""
Driver for the k0s-on-OVH platform. Replaces the Makefile: same phases, same
per-environment isolation, but in Python (stdlib only).

Phases:
  infra      terraform apply nodes + dns; render k0sctl.<env>.yaml
  cluster    k0sctl apply; write kubeconfig.<env>
  platform   terraform apply bootstrap (Cilium + ArgoCD + root app-of-apps)
  up         infra -> cluster -> platform

Every command takes --env {dev,qa,prod} (default: dev). Each environment has its
own tfvars, its own Terraform state key, its own kubeconfig and k0sctl config,
so environments never collide.

Examples:
  ./scripts/platform.py prepare --macos
  ./scripts/platform.py secrets-template
  ./scripts/platform.py infra --env dev
  ./scripts/platform.py platform --env dev --git-ref feature/my-branch
  ./scripts/platform.py up --env prod
  ./scripts/platform.py plan --phase platform --env qa
  ./scripts/platform.py destroy --env dev            # platform then infra

Credentials come from the environment, never from files:
  TF_VAR_ovh_application_key / _secret, TF_VAR_ovh_consumer_key   (OVH API)
  TF_VAR_ovh_s3_access_key / TF_VAR_ovh_s3_secret_key             (state backend)
"""
from __future__ import annotations

import argparse
from contextlib import contextmanager
import json
import os
import shlex
from shutil import which
import subprocess
import sys
import tempfile
from pathlib import Path

VALID_ENVS = ("dev", "qa", "prod")

REPO_ROOT = Path(__file__).resolve().parent.parent
TF_DIR = REPO_ROOT / "terraform"
BOOT_DIR = REPO_ROOT / "terraform" / "bootstrap"
BACKEND_HCL = "environments/backend.hcl"  # relative to a terraform -chdir
LOCAL_ENV_FILE = REPO_ROOT / ".env.ovh"
MACOS_BREW_PACKAGES = {
    "terraform": "terraform",
    "kubectl": "kubectl",
    "helm": "helm",
    "jq": "jq",
    "k0sctl": "k0sproject/tap/k0sctl",
}
SECRETS_TEMPLATE = LOCAL_ENV_FILE


# --------------------------------------------------------------------------- #
# small shell helpers
# --------------------------------------------------------------------------- #
class StepError(RuntimeError):
    pass


def _fmt(cmd: list[str]) -> str:
    return " ".join(cmd)


def run(cmd: list[str], *, cwd: Path | None = None, capture: bool = False) -> str:
    """Run a command, streaming output. Raise StepError on non-zero exit."""
    where = f"  (in {cwd})" if cwd else ""
    print(f"\n$ {_fmt(cmd)}{where}", flush=True)
    if capture:
        proc = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True)
        if proc.returncode != 0:
            sys.stderr.write(proc.stdout)
            sys.stderr.write(proc.stderr)
            raise StepError(f"command failed ({proc.returncode}): {_fmt(cmd)}")
        return proc.stdout.strip()
    proc = subprocess.run(cmd, cwd=cwd)
    if proc.returncode != 0:
        raise StepError(f"command failed ({proc.returncode}): {_fmt(cmd)}")
    return ""


def tf(*args: str, cwd: Path, capture: bool = False) -> str:
    return run(["terraform", *args], cwd=cwd, capture=capture)


def load_local_env() -> None:
    """
    Load simple `export NAME=value` entries from .env.ovh if present.

    Existing process environment values win, so CI or a developer shell can
    override the local file.
    """
    if not LOCAL_ENV_FILE.exists():
        return

    for line in LOCAL_ENV_FILE.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        try:
            parts = shlex.split(line)
        except ValueError as e:
            raise StepError(f"could not parse {LOCAL_ENV_FILE.name}: {e}") from e

        if parts and parts[0] == "export":
            parts = parts[1:]
        if len(parts) != 1 or "=" not in parts[0]:
            raise StepError(f"unsupported line in {LOCAL_ENV_FILE.name}: {line}")

        name, value = parts[0].split("=", 1)
        if name and (name not in os.environ or os.environ[name] == "REPLACE_ME"):
            os.environ[name] = value


@contextmanager
def backend_secret_config():
    """
    Pass OVH Object Storage credentials to Terraform without committing them.

    The file is created under the OS temp directory with 0600 permissions and
    removed immediately after `terraform init` returns.
    """
    access_key = os.environ.get("TF_VAR_ovh_s3_access_key")
    secret_key = os.environ.get("TF_VAR_ovh_s3_secret_key")
    if not access_key or not secret_key:
        raise StepError(
            "set both TF_VAR_ovh_s3_access_key and TF_VAR_ovh_s3_secret_key for the state backend."
        )
    if "REPLACE_ME" in (access_key, secret_key):
        raise StepError(
            "replace TF_VAR_ovh_s3_access_key and TF_VAR_ovh_s3_secret_key with real OVH Object Storage S3 credentials."
        )

    fd, path = tempfile.mkstemp(prefix="ovh-backend-", suffix=".hcl")
    try:
        os.fchmod(fd, 0o600)
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(f"access_key = {json.dumps(access_key)}\n")
            f.write(f"secret_key = {json.dumps(secret_key)}\n")
        yield [f"-backend-config={path}"]
    finally:
        try:
            os.unlink(path)
        except FileNotFoundError:
            pass


def require_tools(*tools: str) -> None:
    missing = [t for t in tools if which(t) is None]
    if missing:
        raise StepError(f"missing required tool(s) on PATH: {', '.join(missing)}")


def do_prepare(*, macos: bool) -> None:
    if not macos:
        raise StepError("prepare currently requires --macos.")
    if sys.platform != "darwin":
        raise StepError("prepare --macos can only run on macOS.")

    require_tools("brew")
    missing_formulae = [
        formula for command, formula in MACOS_BREW_PACKAGES.items() if which(command) is None
    ]
    if missing_formulae:
        run(["brew", "install", *missing_formulae])
    else:
        print(">> all required tools are already on PATH")

    print("\n>> verifying installed tools")
    for cmd in (
        ["terraform", "version"],
        ["k0sctl", "version"],
        ["kubectl", "version", "--client"],
        ["helm", "version"],
        ["jq", "--version"],
    ):
        run(cmd)


def do_secrets_template() -> None:
    if SECRETS_TEMPLATE.exists() and SECRETS_TEMPLATE.stat().st_size > 0:
        raise StepError(f"{SECRETS_TEMPLATE} already exists; refusing to overwrite it.")

    SECRETS_TEMPLATE.write_text(
        "\n".join(
            [
                'export TF_VAR_ovh_application_key="REPLACE_ME"',
                'export TF_VAR_ovh_application_secret="REPLACE_ME"',
                'export TF_VAR_ovh_consumer_key="REPLACE_ME"',
                'export TF_VAR_ovh_s3_access_key="REPLACE_ME"',
                'export TF_VAR_ovh_s3_secret_key="REPLACE_ME"',
                "",
            ]
        )
    )
    SECRETS_TEMPLATE.chmod(0o600)
    print(f">> wrote {SECRETS_TEMPLATE}")
    print(">> fill it from OVH Secrets Manager, then run: source .env.ovh")


# --------------------------------------------------------------------------- #
# per-environment paths
# --------------------------------------------------------------------------- #
class Env:
    def __init__(self, name: str):
        if name not in VALID_ENVS:
            raise StepError(f"--env must be one of {VALID_ENVS} (got {name!r})")
        self.name = name

    @property
    def kubeconfig(self) -> Path:
        return REPO_ROOT / f"kubeconfig.{self.name}"

    @property
    def k0sctl_file(self) -> Path:
        return REPO_ROOT / "k0sctl" / f"k0sctl.{self.name}.yaml"

    @property
    def infra_key(self) -> str:
        return f"infra/{self.name}.tfstate"

    @property
    def boot_key(self) -> str:
        return f"bootstrap/{self.name}.tfstate"

    @property
    def infra_tfvars(self) -> str:  # relative to TF_DIR
        return f"environments/{self.name}.tfvars"

    @property
    def boot_tfvars(self) -> str:  # relative to BOOT_DIR
        return f"../environments/bootstrap.{self.name}.tfvars"

    # k0sctl_output_path is passed to terraform relative to TF_DIR
    @property
    def k0sctl_out_rel(self) -> str:
        return f"../k0sctl/k0sctl.{self.name}.yaml"

    # kubeconfig path passed to bootstrap terraform, relative to BOOT_DIR
    @property
    def kubeconfig_rel_to_boot(self) -> str:
        return f"../../kubeconfig.{self.name}"


# --------------------------------------------------------------------------- #
# phases
# --------------------------------------------------------------------------- #
def init_infra(env: Env) -> None:
    with backend_secret_config() as secret_args:
        tf(
            "init", "-reconfigure",
            f"-backend-config={BACKEND_HCL}",
            f"-backend-config=key={env.infra_key}",
            *secret_args,
            cwd=TF_DIR,
        )


def init_boot(env: Env) -> None:
    with backend_secret_config() as secret_args:
        tf(
            "init", "-reconfigure",
            f"-backend-config=../{BACKEND_HCL}",
            f"-backend-config=key={env.boot_key}",
            *secret_args,
            cwd=BOOT_DIR,
        )


def api_host(env: Env) -> str:
    """First controller IP from the infra state — Cilium's k8sServiceHost."""
    host = tf("output", "-raw", "first_controller_ip", cwd=TF_DIR, capture=True)
    if not host:
        raise StepError(
            "could not read first_controller_ip from infra state — run 'infra' first."
        )
    return host


def do_infra(env: Env, *, plan_only: bool = False) -> None:
    require_tools("terraform")
    init_infra(env)
    action = "plan" if plan_only else "apply"
    args = [
        action,
        f"-var-file={env.infra_tfvars}",
        f"-var=k0sctl_output_path={env.k0sctl_out_rel}",
    ]
    if not plan_only:
        args.insert(1, "-auto-approve")
    tf(*args, cwd=TF_DIR)
    if not plan_only:
        print(f"\n>> nodes ready; k0sctl config rendered at {env.k0sctl_file}")


def do_cluster(env: Env) -> None:
    require_tools("k0sctl")
    if not env.k0sctl_file.exists():
        raise StepError(
            f"{env.k0sctl_file} not found — run 'infra --env {env.name}' first."
        )
    run(["k0sctl", "apply", "--config", str(env.k0sctl_file)])
    kubeconfig = run(
        ["k0sctl", "kubeconfig", "--config", str(env.k0sctl_file)], capture=True
    )
    env.kubeconfig.write_text(kubeconfig + "\n")
    env.kubeconfig.chmod(0o600)
    print(f"\n>> kubeconfig written to {env.kubeconfig}")
    print(">> nodes stay NotReady until 'platform' installs Cilium (expected)")


def do_platform(env: Env, *, plan_only: bool = False, git_ref: str | None = None) -> None:
    require_tools("terraform")
    if not env.kubeconfig.exists():
        raise StepError(
            f"{env.kubeconfig} not found — run 'cluster --env {env.name}' first."
        )
    init_boot(env)
    host = api_host(env)
    print(f">> using kube API host: {host}")
    action = "plan" if plan_only else "apply"
    common_args = [
        f"-var-file={env.boot_tfvars}",
        f"-var=kubeconfig_path={env.kubeconfig_rel_to_boot}",
        f"-var=k8s_service_host={host}",
    ]
    if git_ref:
        common_args.append(f"-var=git_target_revision={git_ref}")
    if plan_only:
        tf(action, *common_args, cwd=BOOT_DIR)
        return

    # On a clean cluster, kubernetes_manifest.root_app cannot be planned until
    # the ArgoCD Application CRD exists. Install Cilium + ArgoCD first, then run
    # the full apply that creates the root app and reconciles any drift.
    tf(
        "apply", "-auto-approve",
        "-target=helm_release.cilium",
        "-target=kubernetes_namespace.argocd",
        "-target=helm_release.argocd",
        *common_args,
        cwd=BOOT_DIR,
    )
    tf("apply", "-auto-approve", *common_args, cwd=BOOT_DIR)
    if not plan_only:
        print("\n>> Cilium + ArgoCD up; ArgoCD now syncs the app-of-apps from Git")


def do_up(env: Env, *, git_ref: str | None = None) -> None:
    do_infra(env)
    do_cluster(env)
    do_platform(env, git_ref=git_ref)


def do_destroy(env: Env) -> None:
    # Tear down in reverse order: platform first (if a cluster exists), then infra.
    if env.kubeconfig.exists():
        init_boot(env)
        host = api_host(env)
        tf(
            "destroy", "-auto-approve",
            f"-var-file={env.boot_tfvars}",
            f"-var=kubeconfig_path={env.kubeconfig_rel_to_boot}",
            f"-var=k8s_service_host={host}",
            cwd=BOOT_DIR,
        )
    else:
        print(">> no kubeconfig; skipping platform destroy")
    init_infra(env)
    tf(
        "destroy", "-auto-approve",
        f"-var-file={env.infra_tfvars}",
        f"-var=k0sctl_output_path={env.k0sctl_out_rel}",
        cwd=TF_DIR,
    )


def do_clean() -> None:
    removed = []
    for pattern in ("kubeconfig.*",):
        for p in REPO_ROOT.glob(pattern):
            p.unlink()
            removed.append(p.name)
    for p in (REPO_ROOT / "k0sctl").glob("k0sctl.*.yaml"):
        if p.name != "k0sctl.yaml.tmpl":
            p.unlink()
            removed.append(p.name)
    print(">> removed:", ", ".join(removed) if removed else "(nothing)")


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="platform.py",
        description="Provision the k0s-on-OVH platform, per environment.",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__,
    )
    sub = p.add_subparsers(dest="command", required=True)

    def add_env(sp: argparse.ArgumentParser) -> None:
        sp.add_argument(
            "--env", choices=VALID_ENVS, default="dev",
            help="target environment (default: dev)",
        )

    def add_git_ref(sp: argparse.ArgumentParser) -> None:
        sp.add_argument(
            "--git-ref",
            help="Git branch, tag, or commit for the ArgoCD root app to track",
        )

    prepare = sub.add_parser(
        "prepare",
        help="install local developer tools for this platform",
    )
    prepare.add_argument(
        "--macos",
        action="store_true",
        help="install terraform, kubectl, helm, jq, and k0sctl using Homebrew",
    )

    sub.add_parser(
        "secrets-template",
        help="create a local .env.ovh template for OVH credentials",
    )

    for name, help_text in (
        ("infra", "terraform apply nodes + dns; render k0sctl.<env>.yaml"),
        ("cluster", "k0sctl apply; write kubeconfig.<env>"),
        ("destroy", "destroy platform (if any) then infra"),
    ):
        add_env(sub.add_parser(name, help=help_text))

    platform = sub.add_parser(
        "platform",
        help="terraform apply bootstrap (Cilium + ArgoCD + root app)",
    )
    add_env(platform)
    add_git_ref(platform)

    up = sub.add_parser("up", help="infra -> cluster -> platform")
    add_env(up)
    add_git_ref(up)

    plan = sub.add_parser("plan", help="dry-run a phase (infra or platform)")
    plan.add_argument("--phase", choices=("infra", "platform"), required=True)
    add_env(plan)
    add_git_ref(plan)

    sub.add_parser("clean", help="remove generated kubeconfigs and k0sctl configs")
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        load_local_env()

        if args.command == "prepare":
            do_prepare(macos=args.macos)
            return 0

        if args.command == "secrets-template":
            do_secrets_template()
            return 0

        if args.command == "clean":
            do_clean()
            return 0

        if args.command == "plan":
            env = Env(args.env)
            if args.phase == "infra":
                if args.git_ref:
                    raise StepError("--git-ref is only valid with '--phase platform'")
                do_infra(env, plan_only=True)
            else:
                do_platform(env, plan_only=True, git_ref=args.git_ref)
            return 0

        env = Env(args.env)
        if args.command == "platform":
            do_platform(env, git_ref=args.git_ref)
        elif args.command == "up":
            do_up(env, git_ref=args.git_ref)
        else:
            {
                "infra": do_infra,
                "cluster": do_cluster,
                "destroy": do_destroy,
            }[args.command](env)
        return 0
    except StepError as e:
        print(f"\nERROR: {e}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("\ninterrupted", file=sys.stderr)
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
