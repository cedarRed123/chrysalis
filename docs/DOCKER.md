## Using Docker

### Page and worker

```shell
git clone https://github.com/cedarRed123/chrysalis
cd chrysalis
echo "WORKER_TOKEN=$(openssl rand -hex 32)" > .env
docker compose up -d --build
```

Open `http://localhost:3000`. `PORT` in `.env` changes the port. The worker is only
reachable from the page's container.

Over plain HTTP, browsers switch off some features on addresses other than `localhost`,
so put it behind HTTPS to use it from other devices. There is no login: anyone who can
open the page can use the worker.

The worker nodes screen in Settings needs the systemd setup in
[deploy/README.md](../deploy/README.md). With Docker, set `WORKER_ADDRESS` on the web
container to send conversions to a worker on another computer.

### Page only

```shell
docker build -t chrysalis-web .
docker run -d --restart unless-stopped -p 3000:80 --name chrysalis chrysalis-web
```

Everything then runs in the browser. The build arguments are the `PUB_` variables in
[`.env.example`](../.env.example); they are fixed when the image is built.
