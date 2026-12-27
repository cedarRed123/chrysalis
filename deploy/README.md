# Running Chrysalis on your own server

Chrysalis is a static page plus an optional worker. Without a worker, set
`PUB_WORKER_URL=` when building and everything runs in the browser.

You need nginx, systemd, Python 3, ffmpeg, LibreOffice, poppler-utils, Bun and Rust.

1. **Page:** `PUB_ENV=production PUB_WORKER_URL=/worker bun run build`
   (see `.env.example` for the other variables), then copy `build/` to `/srv/chrysalis`.
2. **Worker:** `cargo build --release` in `worker/`, then copy `target/release/vert-worker`
   to `/usr/local/bin/`. Create `/etc/chrysalis/worker.env` (mode 600) with
   `WORKER_TOKEN=<a long random string>`.
   Optional: `WORKER_BIND`, `WORKER_JOBS` (conversions at once), `SOFFICE` (path to LibreOffice).
3. **Nodes screen:** copy `chrysalis-nodes.py` to `/usr/local/sbin/chrysalis-nodes` (executable).
   Overrides go in `/etc/chrysalis/nodes.env`; the variables are listed at the top of the script.
4. **Services:** copy the `.service` and `.socket` files to `/etc/systemd/system/`, then
   `systemctl enable --now chrysalis-worker chrysalis-nodes.socket` and
   `chrysalis-nodes mode nodes-first`, which writes the nginx upstream.
5. **nginx:** adapt `nginx.example.conf`. Keep it behind a login.

## Adding a worker node

With Docker, Dockge or Portainer: use [worker-node.compose.yml](worker-node.compose.yml).
Pulling the image again updates it.

Without Docker: run the worker with the same `WORKER_TOKEN` and a `WORKER_BIND` address the
server can reach (Windows: `worker/start-worker.ps1`).

Then add the address in Settings, Processing. Files and the token travel over plain HTTP, so use a network you
trust or a VPN such as WireGuard or Tailscale. "Needs update" means the node runs an older
worker; its jobs go to the next one.
