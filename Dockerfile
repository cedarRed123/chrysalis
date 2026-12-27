FROM oven/bun AS builder

WORKDIR /app

ARG PUB_ENV=production
ARG PUB_WORKER_URL
ARG PUB_DISABLE_FAILURE_BLOCKS=true

ENV PUB_ENV=${PUB_ENV}
ENV PUB_WORKER_URL=${PUB_WORKER_URL}
ENV PUB_DISABLE_FAILURE_BLOCKS=${PUB_DISABLE_FAILURE_BLOCKS}

COPY package.json bun.lock ./

RUN apt-get update && \
	apt-get install -y --no-install-recommends git && \
	rm -rf /var/lib/apt/lists/*

RUN bun install --frozen-lockfile

COPY . ./

RUN bun run build

FROM nginx:stable-alpine

EXPOSE 80/tcp

# the worker to send conversions to; unused when built without PUB_WORKER_URL
ENV NGINX_ENTRYPOINT_LOCAL_RESOLVERS=1
ENV NGINX_ENVSUBST_FILTER=^(WORKER_|NGINX_LOCAL_RESOLVERS)
ENV WORKER_ADDRESS=worker:8080
ENV WORKER_TOKEN=

COPY ./nginx/default.conf.template /etc/nginx/templates/default.conf.template

COPY --from=builder /app/build /usr/share/nginx/html

HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
	CMD curl --fail --silent --output /dev/null http://localhost || exit 1
