env_file = "infrastructure/k8s/.env.k8s.local"
rendered_dir = "infrastructure/k8s/rendered"

watch_file(env_file)
watch_file("infrastructure/k8s/render.sh")
watch_file("infrastructure/k8s/namespace.yaml")
watch_file("infrastructure/k8s/postgres.yaml")
watch_file("infrastructure/k8s/api.yaml")
watch_file("infrastructure/k8s/web.yaml")
watch_file("infrastructure/k8s/templates/configmap.yaml.tpl")
watch_file("infrastructure/k8s/templates/secret.yaml.tpl")
watch_file("infrastructure/k8s/templates/kustomization.yaml.tpl")
watch_file("infrastructure/k8s/templates/ingress.yaml.tpl")

def parse_env_file(path):
    values = {}
    for raw_line in str(read_file(path)).split("\n"):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("export "):
            line = line[len("export "):]
        if "=" not in line:
            continue

        key, value = line.split("=", 1)
        key = key.strip()
        value = value.strip()
        if len(value) >= 2:
            if (value[0] == "\"" and value[-1] == "\"") or (value[0] == "'" and value[-1] == "'"):
                value = value[1:-1]
        values[key] = value
    return values

env = parse_env_file(env_file)

required = [
    "API_IMAGE",
    "WEB_IMAGE",
    "FINSNAP_API_BASE",
]

missing = []
for key in required:
    if not env.get(key):
        missing.append(key)

if missing:
    fail("%s must define: %s" % (env_file, ", ".join(missing)))

local(
    "set -a && source %s && set +a && bash infrastructure/k8s/render.sh %s" % (env_file, rendered_dir),
    quiet=True,
)

if env.get("TILT_BUILD_IMAGES", "false").lower() == "true":
    docker_build(
        env["API_IMAGE"],
        ".",
        dockerfile="apps/finsnap-api/Dockerfile.api",
        ignore=[
            ".git",
            "target",
            rendered_dir,
        ],
    )

    docker_build(
        env["WEB_IMAGE"],
        ".",
        dockerfile="apps/finsnap-ui/Dockerfile.web",
        build_args={
            "FINSNAP_API_BASE": env["FINSNAP_API_BASE"],
            "GOOGLE_DESKTOP_CLIENT_ID": env.get("GOOGLE_DESKTOP_CLIENT_ID", ""),
            "FACEBOOK_APP_ID": env.get("FACEBOOK_APP_ID", ""),
        },
        ignore=[
            ".git",
            "target",
            rendered_dir,
        ],
    )

k8s_yaml(kustomize(rendered_dir))

k8s_resource(
    "finsnap-postgres",
    port_forwards=["5432:5432"],
)

k8s_resource(
    "finsnap-api",
    port_forwards=["3001:3001"],
    resource_deps=["finsnap-postgres"],
)

k8s_resource(
    "finsnap-web",
    port_forwards=["3000:80"],
    resource_deps=["finsnap-api"],
)
