# FileTerm Web (Docker)

Run FileTerm as a native self-hosted Web application in Docker. The image bundles the Rust backend and React interface on HTTP port `34538` (by default). You can open FileTerm directly on your LAN, or put it behind an external HTTPS reverse proxy such as **Nginx** or **Apache**.

> **Do I need to install or configure Caddy?**
>
> **No.** FileTerm uses an embedded HTTP/Basic-Auth gateway internally inside the container (powered by Caddy), just like other images embed an internal application server. You do **not** install, configure, or expose Caddy on your host — treat FileTerm as a normal HTTP service on port `34538` and point Nginx, Apache, or your existing reverse proxy to it.

## Quick start on a Linux host or NAS (LAN access)

Docker Hub stores the image; it does not choose the container's network mode. Docker, Compose, or the NAS container manager makes that choice ([Compose `network_mode` reference](https://docs.docker.com/reference/compose-file/container-spec/#network_mode)). For direct LAN access on Linux or a NAS, use host networking and set `FILETERM_WEB_LISTEN=0.0.0.0`. The image defaults this listener to `127.0.0.1`, so host networking alone leaves FileTerm available only on the host itself.

This follows the Home Assistant Container pattern: use host networking and open the service at the host's IP and port. Home Assistant's Synology instructions use Host network mode and the NAS IP as well ([Linux guide](https://www.home-assistant.io/installation/linux), [Synology guide](https://www.home-assistant.io/installation/alternative/)). With host networking, do not add a port mapping.

```bash
docker volume create fileterm-data
docker run -d \
  --name fileterm-web \
  --restart unless-stopped \
  --network host \
  --env FILETERM_WEB_PORT=34538 \
  --env FILETERM_WEB_LISTEN=0.0.0.0 \
  --volume fileterm-data:/data \
  --cap-drop ALL \
  --security-opt no-new-privileges:true \
  st0ff3l/fileterm:v2.3.4-beta.15
```

The same image is also available as `ghcr.io/st0ff3l/fileterm:v2.3.4-beta.15`.

Open `http://<NAS-LAN-IP>:34538` (for example, `http://192.168.1.10:34538`). `0.0.0.0` listens on all NAS interfaces. In Synology Container Manager, choose **Host** for Network and set `FILETERM_WEB_LISTEN` to `0.0.0.0`. If DSM Firewall is enabled, allow TCP port `34538` from your LAN.

On a new data volume without deployment credentials, sign in with `admin` / `admin`; FileTerm requires you to set a new password before opening the workspace, but changing the username is optional. Keep the HTTP listener on a trusted network. For public access, use an HTTPS reverse proxy and configure a strong login before exposing it.

Keep the `fileterm-data` volume when upgrading or recreating the container. It stores FileTerm settings, profiles, session secrets, and the browser-managed login. Back it up before moving or removing it.

To set deployment credentials instead of using the first-login flow, add `--env-file ./fileterm.env` to `docker run` and create a private file with `FILETERM_WEB_USERNAME` and `FILETERM_WEB_PASSWORD`. Keep that file out of source control. Deployment credentials take precedence over the browser-managed account.

## Compose from a source checkout

Run from the repository root. Use a matching GitHub release tag for the image:

```bash
export FILETERM_WEB_IMAGE=st0ff3l/fileterm:v2.3.4-beta.15
docker compose -f apps/tauri/web/compose.yaml pull
docker compose -f apps/tauri/web/compose.yaml up -d --no-build
```

For GHCR, use `ghcr.io/st0ff3l/fileterm:v2.3.4-beta.15`. To build from the checkout instead, leave `FILETERM_WEB_IMAGE` unset and run `docker compose -f apps/tauri/web/compose.yaml up -d --build`.

Open `http://<host>:34538` from a device that can reach the Docker host. When you run this Compose file on the same machine, `http://localhost:34538` also works. The service uses host networking and listens on all host interfaces. For a new data volume with no deployment credentials, sign in with `admin` / `admin`. FileTerm opens **Settings → Web Login** and requires a new password before opening the workspace. You can change both the username and password there. FileTerm stores a password hash in `/data/.web-account.json`. Set `FILETERM_WEB_PORT` to use another port.

Keep first-time setup on a trusted network, or specify credentials at deployment. Deployment credentials take precedence over the stored account and are managed through Docker. Set `FILETERM_WEB_USERNAME` with a password to override the username. A deployment password also gives an administrator a way to recover access from the server.

```bash
FILETERM_WEB_PASSWORD='change-me-now' \
  docker compose -f apps/tauri/web/compose.yaml up -d --no-build
```

Or pass a pre-hashed bcrypt password (generated using the `caddy` binary already bundled inside the FileTerm image, so you do not need to pull or install Caddy separately):

```bash
HASH="$(docker run --rm --entrypoint caddy st0ff3l/fileterm:v2.3.4-beta.15 hash-password --plaintext 'change-me-now')"
FILETERM_WEB_PASSWORD_HASH="$HASH" \
  docker compose -f apps/tauri/web/compose.yaml up -d --no-build
```

Set `FILETERM_WEB_DISABLE_AUTH=true` only when an authenticated reverse proxy handles sign-in. `apps/tauri/web/compose.yaml` does not include `FILETERM_WEB_DISABLE_AUTH` by default; add it under `services.fileterm.environment:` (or pass `-e FILETERM_WEB_DISABLE_AUTH=true` to `docker run`) if needed.

## External HTTPS reverse proxy (Nginx, Apache)

If you already expose services over HTTPS with **Nginx** or **Apache** on the same host, add FileTerm as another site/virtual host and leave `FILETERM_WEB_TLS=off` (the default) so your reverse proxy handles HTTPS and certificates.

### Recommended HTTPS setup: same-host Nginx or Apache (`http://127.0.0.1:34538`)

In `v2.3.4-beta.15`, this is the copy-ready configuration for external HTTPS reverse proxies:

1. Run FileTerm with `network_mode: host` and set `FILETERM_WEB_LISTEN=127.0.0.1` (for `apps/tauri/web/compose.yaml`, pass `FILETERM_WEB_LISTEN=127.0.0.1` or set it in `environment:`). Omit Docker `ports:` mappings.
2. Point your host-local Nginx or Apache proxy to `http://127.0.0.1:34538`, preserve `Host`, forward `X-Forwarded-Host` and `X-Forwarded-Proto`, and enable WebSockets:

   **Nginx example:**

   ```nginx
   location / {
       proxy_pass http://127.0.0.1:34538;
       proxy_http_version 1.1;
       proxy_set_header Upgrade $http_upgrade;
       proxy_set_header Connection "upgrade";
       proxy_set_header Host $host;
       proxy_set_header X-Forwarded-Host $http_host;
       proxy_set_header X-Forwarded-Proto $scheme;
   }
   ```

   **Apache note:** this example requires Apache HTTP Server 2.4.47 or later, with `mod_proxy`, `mod_proxy_http`, and `mod_headers` enabled. Preserve the host (`ProxyPreserveHost On`), pass `RequestHeader set X-Forwarded-Proto "https"`, and enable WebSocket upgrades (`ProxyPass / http://127.0.0.1:34538/ upgrade=websocket`).

3. Configure a strong FileTerm login before enabling public access.

### Limitation for Docker `bridge` / shared-network HTTPS proxies (`v2.3.4-beta.15`)

In `v2.3.4-beta.15`, the container's internal HTTP listener only trusts loopback reverse-proxy headers (`127.0.0.1/32` and `::1/128`) when `FILETERM_WEB_LISTEN=127.0.0.1` is set.

If you run FileTerm in Docker `bridge` mode (or on a shared Docker network with a containerized reverse proxy), you must set `FILETERM_WEB_LISTEN=0.0.0.0` inside the container. In that mode, the internal listener does not trust `X-Forwarded-Proto: https` from the bridge/container gateway and falls back to `http`:

- **Plain HTTP** access over a bridge/LAN port works.
- **External HTTPS** reverse proxying (such as containerized Nginx/Apache over a shared Docker network or port mapping) can load the HTML page, **but login (`POST /api/web/login`), RPC (`POST /api/rpc`), and terminal WebSockets (`/api/ws`) can fail with `403 Origin mismatch`**.

Until configurable trusted proxy CIDRs are added, put an external **HTTPS** reverse proxy on the host (or in `host` network) pointing to `http://127.0.0.1:34538` with FileTerm using `host` networking and `FILETERM_WEB_LISTEN=127.0.0.1`.

## Host networking vs. bridge networking

The quick-start command and source-checkout Compose file use `host` networking and listen on `0.0.0.0:34538`, making FileTerm reachable via your host's LAN IP (the same pattern as Home Assistant Container). Host networking shares the host network stack and reduces isolation. Do not add `ports:` together with `network_mode: host`.

FileTerm's Docker image defaults `FILETERM_WEB_LISTEN` to `127.0.0.1`. Set it to `0.0.0.0` for direct LAN access or when publishing ports in bridge mode. Host networking also lets FileTerm reach an SSH server on the Docker host via `127.0.0.1:22`. Docker Desktop requires its optional host networking support.

In bridge mode (for plain HTTP local testing or when you do not use an external HTTPS proxy), to connect from FileTerm to an SSH server running on the Docker host itself, use the host's reachable non-loopback IP or `host.docker.internal` (with `host-gateway` on Linux). Note that if `sshd` on the Docker host listens **only** on `127.0.0.1:22`, a bridge container still cannot reach it via `host.docker.internal` — either use `host` networking or configure `sshd` to listen on a reachable host/bridge interface. The source-checkout Compose file can be switched to bridge mode like this:

```yaml
services:
  fileterm:
    network_mode: bridge
    extra_hosts:
      - 'host.docker.internal:host-gateway'
    ports:
      - '127.0.0.1:34538:34538'
    environment:
      FILETERM_WEB_PORT: '34538'
      FILETERM_WEB_LISTEN: '0.0.0.0'
```

With this alias, use `host.docker.internal` as the SSH host name when connecting to the Docker host from FileTerm (provided `sshd` accepts connections on that interface).

## Optional built-in TLS and authentication details

> Skip the TLS options below if Nginx, Apache, or another external reverse proxy already handles HTTPS in front of FileTerm.

- **Built-in self-signed TLS (no external proxy)**: set `FILETERM_WEB_TLS=internal` and connect over HTTPS. Trust the generated internal CA certificate on your client devices.
- **Custom certificate (no external proxy)**: mount readable PEM files (readable by UID `10001`) into the container under `volumes:` and set `FILETERM_WEB_TLS_CERT` and `FILETERM_WEB_TLS_KEY` under `environment:`. Note that `apps/tauri/web/compose.yaml` does not define `FILETERM_WEB_TLS_CERT` or `FILETERM_WEB_TLS_KEY` by default.
- **Internal container gateway**: inside the container, `fileterm-web` listens only on a private Unix socket and checks request origins (`Origin` against `X-Forwarded-Host` / `Host` and `X-Forwarded-Proto`). A bundled internal Caddy process serves as the container's HTTP/Basic-Auth/optional-TLS listener in front of that socket — you do not configure or manage it as an external proxy. When `FILETERM_WEB_LISTEN=127.0.0.1` is set, this internal listener automatically trusts loopback proxies (`127.0.0.1/32` and `::1/128`).
- **Authentication**: if `FILETERM_WEB_PASSWORD` or `FILETERM_WEB_PASSWORD_HASH` is set at deploy time, the container's internal listener enforces HTTP Basic Auth. Otherwise, FileTerm's own login page issues an `HttpOnly` session cookie to protect RPC, file transfers, and WebSocket upgrades; changing credentials in **Settings → Web Login** revokes the previous cookie and closes active WebSockets. The unauthenticated `/healthz` endpoint returns service metadata only. The standalone development binary also supports a loopback HTTP listener without the container's Basic Auth layer.

## Image tags and resource sizing

Use the exact release tag, such as `st0ff3l/fileterm:v2.3.4-beta.15`. It contains both `linux/amd64` and `linux/arm64`; Docker selects the matching platform automatically. The `-amd64` and `-arm64` tags are available for explicitly selecting one architecture and are not separate application versions.

The current beta release does not publish a `latest` tag. Always specify a version; an untagged `docker pull st0ff3l/fileterm` tries `latest` and will fail until that alias is published. Pre-releases should not move `latest`; reserve it for a stable release if you choose to offer that alias.

FileTerm does not yet publish a tested minimum CPU or memory requirement, and the Compose file does not set hard resource limits. Start with Docker's normal resource allocation, then monitor usage under the number of concurrent sessions you expect before adding limits.

## Architecture, data persistence, and upgrades

- **Native Web stack**: the React renderer detects the `Web` runtime via `/api/bootstrap`, routes RPC calls to `POST /api/rpc`, streams events and terminal output over `/api/ws`, renders native sub-windows via modal overlays (`WebWindowOverlayHost`), and transfers browser files through `/api/web/*`.
- **Container boundary**: local terminals, local file browsing, SSH agents, and network connections run inside the container as its configured user environment. Mount host directories or SSH keys explicitly if needed.
- **Persistent volume (`/data`)**: `fileterm-data` stores FileTerm profiles/settings, `/data/.machine-id` (for encrypted credential compatibility), `/data/.session-secret`, and the browser-managed Web account when configured. Keep the named volume across container rebuilds and image upgrades.

### Existing data volumes

The image runs as UID/GID `10001:10001`. New named volumes are initialized with that ownership. If your named volume was created by an older root-based image, stop FileTerm and back it up before changing its ownership. Replace `web_fileterm-data` with your actual named volume.

```bash
docker compose -f apps/tauri/web/compose.yaml stop
docker run --rm --mount type=volume,source=web_fileterm-data,target=/data \
  debian:bookworm-slim chown -hR 10001:10001 /data
```

Keep the existing `.machine-id` and credential files. For a host bind mount, give UID/GID `10001:10001` access to the required directory according to your host's permissions.

## Release automation

Pushing a validated `v*` release tag starts the desktop build and the Docker build in the same GitHub Actions run. The Docker job tests both Linux architectures before publishing a multi-platform image with the exact Git tag to Docker Hub and GHCR. Each pre-release keeps its own version tag.

The release job uses the GitHub Actions repository variable `DOCKERHUB_USERNAME` and the secret `DOCKERHUB_TOKEN` (a Docker Hub personal access token with Read & Write permission). The Docker Hub repository and GHCR package must be public for users to pull anonymously.

## Acceptance tests

With Docker, Python 3, `playwright` (`sync_playwright`), and Chromium/Chrome installed:

```bash
docker build -f apps/tauri/web/Dockerfile -t fileterm-web:local .
FILETERM_TEST_NETWORK=host FILETERM_TEST_TLS=1 bash apps/tauri/web/tests/run.sh fileterm-web:local
```

For a local bridge smoke test, omit `FILETERM_TEST_NETWORK=host`. On macOS with Chrome installed, pass `FILETERM_TEST_CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"`. The suite verifies HTTP Basic Auth, `HttpOnly` session cookies, same-origin checks, Playwright browser UI flows (creating a host profile, opening a local terminal, zero console/page errors), persistence across container restarts, and `FILETERM_WEB_TLS=internal`.
