---
name: docker
description: Put an app in a container, write a small, safe Dockerfile and a compose file, and find out why a container won't run. Use for Docker, Podman, images and docker compose.
license: MIT
metadata:
  title: Docker and containers
  group: code
  credit: Chuck
  hint: Dockerfiles, compose, containers that won't run
  files: dockerfile, *.dockerfile, docker-compose.yml, docker-compose.yaml, compose.yml, compose.yaml, containerfile
  when: docker/dockerfile/docker compose/podman/container/containers/containerize/containerise/dockerize/docker image + @make/app/in a/put/smaller/keeps restarting/restarting/@broken/image/network/volume/postgres/gb/build/slow/port/permission/clean up, docker, image/container/dockerfile/compose + gb/shrink it/smaller/layers/alpine/build takes/docker/wont start, docker + build/image/images/container + takes/slow/minutes/too big/faster/fails
---

# Containers

## A good Dockerfile

1. **Two stages**: one that builds, with all tools, and one that only runs. The second starts from something small and known: `-slim`, `alpine`, distroless. Alpine's C library trips Python wheels and some Node modules; then `-slim`.
2. **What changes rarely comes first**: the lock file, install the dependencies, only then `COPY . .`. Otherwise each changed line installs everything again.
3. A version for the base image (`python:3.13-slim`, not `latest`).
4. **Not as root**: `USER app`, with an id that fits the volumes.
5. `CMD ["node", "server.js"]` with brackets: it gets the stop signal. Through a shell it doesn't, and each stop takes ten seconds. `--init` if it starts children.
6. Listens on `0.0.0.0`, not `127.0.0.1`. The most common "it runs, but I can't reach it".
7. `.dockerignore`: `.git`, `node_modules`, `.env`, build output.
8. **No secrets** in `ENV`, `ARG` or `COPY`: they stay in the layers. `--mount=type=secret` while building, environment while running.

## Compose

```yaml
services:
  app:
    build: .
    ports: ["127.0.0.1:8080:8080"]
    env_file: .env
    depends_on: { db: { condition: service_healthy } }
    restart: unless-stopped
  db:
    image: postgres:17
    volumes: [db:/var/lib/postgresql/data]
    healthcheck: { test: ["CMD-SHELL", "pg_isready -U postgres"], interval: 5s, retries: 10 }
volumes: { db: {} }
```

Between services the **name** is the host (`db:5432`), never `localhost`. A port without `127.0.0.1:` is open to everybody: **Docker goes past `ufw`**. A new major version of Postgres doesn't read the old volume: dump, then read in.

## It doesn't run

`docker compose ps -a`, `docker logs --tail 80 X`, `docker inspect X --format '{{.State.ExitCode}} {{.State.OOMKilled}} {{.State.Error}}'`.

- **Exits at once**: 0 = it had nothing to do in the foreground; 1 = its own error, read the log; 126/127 = can't be started or not found (wrong path, CRLF line ends in the script, wrong processor: `--platform`); 137 = killed, memory; 139 = crash.
- Look inside: `docker run --rm -it --entrypoint sh IMAGE`; a running one `docker exec -it X sh`.
- Files belong to somebody else: user id in the container and on the volume differ. With Podman `:Z` for SELinux, `--userns=keep-id`.
- "No space left": `docker system df`. Clean up with care: `docker image prune`, `builder prune`. **`docker system prune --volumes` and `compose down -v` delete databases.** Ask.

## Too big

`docker history IMAGE`, or `dive`. Usual finds: build tools in the final image, package caches (same `RUN`, `--no-install-recommends`, remove the lists), dev dependencies, `.git`.

Done when it builds from nothing (`--no-cache`), starts, answers from outside, survives `docker restart`, and the data is there after `down` and `up`.
