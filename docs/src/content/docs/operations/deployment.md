---
title: "Deployment"
description: "How components are built and deployed to ZAD (RIG/Quattro/rijksapps) through GitHub Actions."
---

All components are deployed to ZAD (RIG/Quattro/rijksapps) via GitHub Actions. Docker images are pushed to GitHub Container Registry (GHCR).

## How deployment works

### On pull request

A PR only builds and deploys when it carries the `deploy:preview` label. Without that label nothing is built, because a preview costs about half of the repository's runner budget and no required check depends on it. Add the label and the build starts, whether the PR was opened a minute or a month ago:

1. Changed components are detected automatically
2. Docker images are built and pushed to `ghcr.io/<owner>/regelrecht-{component}`, where `<owner>` is the repository owner in lowercase (now `minbzk`), tagged `pr-{N}` and `sha-{commit}`
3. A preview deployment named `pr{N}` is created on ZAD
4. The PR gets a comment with preview URLs

Every later commit on a labelled PR repeats this. Remove the label and the preview and its images are cleaned up.

Only changed components are rebuilt. Any component can also be forced to build by adding its `deploy:<component>` label to the PR (for example `deploy:editor`); those labels are additive and do nothing on their own, since `deploy:preview` is what opens the gate.

The gate is the presence of the label on the PR, checked on every event, not the kind of event. Before this was opt-in, building seven images and a preview environment for every PR accounted for about half of the repository's runner time, while nothing tests against the preview (`E2E (mocked)` runs against mocks). The runner budget goes to the merge queue instead, and a preview is something someone chooses.

Fork PRs never build, labels or not. They have no secrets and a read-only `GITHUB_TOKEN`, so the push to GHCR could not succeed.

### On merge to main

When a PR merges to main, production deployment runs:

1. The `ci-green` job (`script/require-ci-green.sh`) waits for the CI run of the merge commit and lets the builds start only when it is green. No run for that commit blocks as well; a missing CI run is not taken as a pass
2. All changed components are rebuilt with the merge commit SHA
3. Components are deployed to the `regelrecht` deployment on ZAD
4. Production URLs update within minutes

`deploy-preview` and `deploy-production` each deploy all components in a single ZAD task. ZAD lets a task give way to a newer task that covers the same deployment, so two tasks for one deployment side by side would push each other aside.

### The build cache

Image builds read their layer cache from tags in `regelrecht-buildcache` on GHCR, and only builds on main write them. The slow layer of a Rust image is `cargo chef cook`, which compiles every dependency. When only the deploy wrote that layer, a deploy that did not go ahead left it on an old `Cargo.lock`, and every PR compiled all dependencies again. `warm-buildcache.yml` therefore builds just the `deps` stage of each Rust Dockerfile on every push to main. It writes the result to a tag of its own, such as `editor-deps` or `pipeline-deps`, and the image builds read that tag next to their own cache tag.

### On PR close, or when the label is removed

The `cleanup-preview` job in `deploy.yml` deletes the `pr{N}` deployment on ZAD with its GitHub environment and deployments, and asks the ZAD cleanup action to remove the PR's `pr-{N}` image tags. No preview keeps running that nobody looks at. Fork PRs are skipped, since they never built anything. All other image cleanup happens nightly, as described below.

### Sleeping previews

Sleep-mode is on for the ZAD project `regel-k4c`, and it applies to the deployments whose name starts with `pr`. A preview goes to sleep 48 hours after its last deploy: ZAD scales it down and puts a small waker in front of it. Production (`regelrecht`) and `upload` do not match that pattern and never sleep.

A visitor wakes a sleeping preview by opening it in a browser, through the waker's wake page. Every new commit on a labelled PR deploys the preview again, which wakes it as well. Once woken, a preview stays up for two hours and then goes back to sleep.

A smoketest or a script cannot click through a wake page, so it wakes the preview through the Operations Manager API first, with `script/zad-wake.sh pr{N}`. That script posts the wake request and polls the status until the preview is awake. zad-cli has no sleep-mode command. The `zad-wake` skill (`.claude/skills/zad-wake/SKILL.md`) says when an agent does this.

The wake request answers 202 when a wake starts and 200 when there is nothing to do. The status response has two fields. `sleep_state` is the deployment's state: `awake`, `sleeping`, `waking` or `disabled`. `state` belongs to the waker page (`starting` or `ready`), and on an awake preview it can stay at `starting` indefinitely, so a script that waits for `ready` alone never finishes.

## Cleanup

`scheduled-cleanup.yml` runs every night. It removes stale `pr{N}` ZAD deployments and GitHub environments, and then runs all image cleanup through one script, `script/ghcr-cleanup.mjs`, in one step. That script removes three kinds of image versions:

- `pr-` tagged versions of closed pull requests, including any the per-PR cleanup missed
- versions whose tags are all of the `sha-` form, that run nowhere and are older than a week
- untagged manifests that no tagged index points to any more

The three belong together because they share the same protection, and two cleaners side by side would not know each other's exceptions:

- Production runs on a `sha-` tag, not on `latest`. A cleaner that goes by tag shape alone would remove the image under the running deployment. The script therefore checks against what ZAD is running at that moment, and removes nothing at all, of any kind, if it cannot get that list.
- Untagged is not the same as garbage. Buildx enables provenance, so every push produces an OCI index carrying the tag plus two untagged children (the platform image and an attestation manifest). The script first builds the reference graph and deletes only untagged versions that do not occur in it. If one manifest lookup fails, every orphan in that package stays. The children of a running index are in that graph, so they are protected twice.

The ZAD cleanup action inventories GitHub environments, and so misses any ZAD deployment whose environment is already gone. `script/prune-orphaned-deployments.sh` works the other way round. Afterwards `script/check-preview-deployments.sh` and `script/check-preview-environments.sh` establish what is actually left, because the cleanup's own report says nothing about the outcome.

The reasoning behind each rule is in the header of the script concerned.

## Debugging a failed preview deploy

Tell a timeout apart from an error first. A message that the wait ran out ("Timed out after 900s waiting for the task; it may still be running") says only that ZAD took longer than the window. The deployment carries on, and the preview usually comes up a little later. Before the window went from 300 to 900 seconds, failed and successful runs overlapped completely in duration ([#1144](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/1144)), so a timeout on its own tells you nothing about the application.

An error with a status or an exception in it is the diagnostic case. Then:

1. Check the container logs: `zad logs <deployment>` (for example `zad logs pr429`)
2. Look for `ERROR` lines. Common causes are migration conflicts, missing environment variables and panics at startup
3. If the database is in a bad state (for example a migration checksum mismatch after renumbering), delete the preview deployment (`zad deployment delete <deployment>`) and re-trigger CI to get a fresh database
4. Do not retry blindly; find the cause first

One failure is harmless: `Could not extract URL from result` with `"status": "superseded"` in the JSON below it. ZAD let the task give way to a newer task covering the same deployment (a new push, or the cleanup of a closed PR). The newer task did the work, and re-running only this job is enough.

### A production deploy that is red on "Wacht tot ZAD de deployment gezond meldt"

The deploy step turns green as soon as ZAD accepts the rollout. ZAD can accept one and still report a component as unhealthy, with `The operation succeeded, but some components are unhealthy` and a line such as `demo (image_pull)`. zad-cli exits 0 on that answer, so the step used to stay green over a component that never came up ([#1651](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/1651)). The message now shows as a warning on the run.

Most of these reports are a registry that did not answer in time, and the cluster keeps pulling the image by itself. `deploy-production` therefore runs `script/await-zad-health.sh` after the deploy step. It asks `zad deployment describe regelrecht` every 15 seconds, for five minutes at most, and passes once ZAD has the image this run sent for every component of the run and reports the status `Healthy` without errors.

A red step prints the status and the errors ZAD reports, each with a category such as `ImagePull` or `CrashLoop`, the resource, and the cluster's message. Five minutes is past the point where the platform asks you to report a failed pull, so look into the failure before re-running the job.

What the check can and cannot establish:

- It reads the platform and asks nothing of the application, so it covers the workers too, which have no URL.
- The status belongs to the whole deployment. A broken component that this run did not touch fails the step as well.
- Only `Healthy` passes. `OutOfSync` can mean leftovers that still need cleaning up on a deployment that runs fine, but the API ranks it above `Progressing`, so it can also be a rollout that is still under way.
- The image list in the answer is what ZAD has saved, which is not proof of what runs. The deploy step waits for the sync of what it saved, and the status read after that describes the cluster. zad-cli v0.13 and later also report which revision is rolled out; the script uses that when it is there, and the CLI the deploy action installs (v0.12.1) does not have it yet.

`deploy-preview` does not run this step.

## Deployed components

| Component | Image | Production URL |
|-----------|-------|----------------|
| Editor | `regelrecht-editor` | `editor.regelrecht.rijks.app` |
| Admin | `regelrecht-admin` | `harvester-admin.regelrecht.rijks.app` |
| Harvester Worker | `regelrecht-harvester-worker` | (no web UI) |
| Enrich Worker | `regelrecht-enrich-worker` | (no web UI) |
| Pipeline API | `regelrecht-pipeline-api` | (no public URL; reached in-cluster) |
| Lawmaking | `regelrecht-lawmaking` | `lawmaking.regelrecht.rijks.app` |
| Demo | `regelrecht-demo` | `demo.regelrecht.rijks.app` |
| Docs | `regelrecht-docs` | `docs.regelrecht.rijks.app` + `regelrecht.rijks.app` (landing) |
| PoC portal | `regelrecht-poc` | `poc.regelrecht.rijks.app` |
| PoC napp | `regelrecht-poc-napp` | (internal; reached through the portal at `/napp/`) |
| PoC wetsgeschiedenis | `regelrecht-poc-wetsgeschiedenis` | (internal; reached through the portal at `/wetsgeschiedenis/`) |
| RegelHet | `regelrecht-regelhet` | (internal; reached through the portal at `/regelhet/`, see [RegelHet](/components/regelhet)) |
| Grafana | `regelrecht-grafana` | `grafana.regelrecht.rijks.app` (built on `main` only; not part of a preview) |

The docs image also serves `/roadmap`, a read-only rendering of the werkpakketten in `docs/src/content/roadmap/` and the JSON file in `docs/src/data/`. It is not a component of its own and has no write path: changing the roadmap means editing those files through a pull request, and every werkpakket page links to its own source on GitHub. The landing page links to it from the footer, next to the documentation and research links; it stays out of the main navigation, which covers the landing page's own sections.

## Health checks

Without the `health-check` service, ZAD checks a component only at TCP level, on its first inbound port. The editor has two HTTP probes for that service to point at, both on port 8000:

| Probe | Path | Answers 200 while |
|-------|------|-------------------|
| Liveness | `/health` | the process serves HTTP |
| Readiness | `/health/ready` | the process takes new requests |

Neither probe looks at the database. A restart does not bring a database back, and the corpus routes keep working without one. A readiness probe that failed with the database would take the only editor pod out of the routing and turn a partial outage into a full one.

The setting lives in ZAD, not in this repository, and it belongs to the component: `editor` is one component in the ZAD project, shared by `regelrecht`, `upload` and every preview, so a change reaches all of them at once. `zadctl component list` shows which deployments use a component, and `zadctl deployment describe <deployment>` which image each one runs.

That is why the readiness probe points at `/health` for now. An editor image from before `/health/ready` existed answers 404 there, because the path falls through to the single-page app, and a pod behind that probe never becomes ready. The `upload` deployment runs such an image (`ghcr.io/minbzk/regelrecht-editor:latest`, from before the move to NederlandseDigitaleDienst), and so does every preview built before the route was added.

```bash
zadctl service config set health-check -c editor \
  --set scheme=http --set port=8000 \
  --set liveness-path=/health --set readiness-path=/health
```

Switch `readiness-path` to `/health/ready` once every deployment of `editor` runs an image that has it. `zadctl service config get health-check` shows what is set; without a setting, ZAD keeps probing the port.

### Stopping

The editor answers 503 on `/health/ready` from the moment it receives SIGTERM. It keeps serving for five more seconds, because the ingress learns a little later than Kubernetes that the pod is on its way out. Then it stops accepting connections and lets the requests in flight finish. There is no limit on that last part of its own: a slow request, such as one through the harvest proxy, holds the process until Kubernetes kills it at the end of the 30-second grace period. Ctrl-C in a terminal skips the five seconds. The code is in `packages/editor-api/src/health.rs`.

The signal handler is what lets the editor stop at all. The editor runs as PID 1 in its container, and the kernel drops a signal sent to PID 1 that the process does not handle. `main` installs the handler before anything slow. A SIGTERM that arrives before the port is open ends the process at once, since there is nothing to drain; one that arrives later starts the drain. Measured with `docker stop -t 30` on 27 November 2026: the image without the handler took 31 seconds, which is the full timeout followed by a kill, and the build with it took 5 ([#2085](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/2085)).

## The demo

The demo (`frontend-demo/`) runs at `demo.regelrecht.rijks.app` as the ZAD component `demo` in the `regelrecht` deployment, with only `publish-on-web` on port 8000. It rolls out with `deploy-preview` and `deploy-production` when `script/deploy-filters.mjs` marks the `demo` component as changed. That happens for changes to the engine crate and the workspace crates it depends on, the workspace-wide Rust files (`packages/Cargo.toml`, `packages/Cargo.lock`, `rust-toolchain.toml`, `schema/`), `frontend-demo/`, `packages/frontend-shared/`, `corpus/demo/`, or `deploy/nginx/`.

The build is the `build-demo` job in `deploy.yml` (`image-name: regelrecht-demo`, `dockerfile: frontend-demo/Dockerfile`, `cache-scope: demo`). The image is covered by `scheduled-cleanup.yml`, which checks `sha-` tags against the running deployment before it deletes anything.

What to check after a change is easiest on a preview (label the PR `deploy:preview`): that the WASM engine loads (network tab: `wasm/pkg/*.wasm` served as `application/wasm`), the slides, the portals of Merijn and Claudia, and one application followed all the way into the case system. The two things in `frontend-demo/nginx.conf` that can break are the SPA fallback to `index.html` and the MIME type for `.wasm`.

The demo needs no secrets to run. With `DEMO_WHY_PASSWORD` and `CLAUDE_CODE_OAUTH_TOKEN` set on the `demo` component, the container also starts the backend of the "why" explanation next to nginx; see [Demo](/components/demo). Without them the button does not appear. Its build takes longer than the other frontends because of the Rust-to-WASM step. The `wasm-builder` stage pins the Rust image to the version in `rust-toolchain.toml` (a pre-commit test, `script/dockerfile-consistency.test.mjs`, fails when the two drift) and pins `wasm-bindgen-cli` to the version in `packages/Cargo.lock`; the build itself fails loudly when that second pair diverges.

## The signup form

The signup form on the landing page posts to `/api/aanmelden` on the docs host. The docs image is static, so its nginx passes that one path to the editor of the same deployment, which checks the fields and posts them to a Mattermost webhook ([Signup form](/components/editor-api#signup-form)). The form thus posts to its own origin, with no CORS involved, and the browser never sees the webhook.

Which editor that is follows from the pod's `HOSTNAME`, the same signal the editor uses to find `pipelineapi`. `docs/signup-backend.sh` runs from `/docker-entrypoint.d` before nginx starts. It derives the deployment (`regelrecht` or `pr<N>`) and writes `/etc/nginx/signup-backend.conf` with the pod's nameserver and the editor's in-cluster name: `<deployment>-editor` plus the first search domain from `resolv.conf`, which in Kubernetes is `<namespace>.svc.cluster.local`, on port 8000. nginx resolves that name per request, so a deployment without an editor still starts and the form gets a 502. Outside the cluster `SIGNUP_BACKEND_URL` on the `docs` component names the target; with neither, the path answers 503. nginx passes `X-Forwarded-For` on as the ingress wrote it, so the editor rate-limits the visitor's address and not the ingress.

The webhook address is set as `SIGNUP_WEBHOOK_URL` on the ZAD component `editor`, not on `docs`. A preview copies the environment of production when it is created, so a preview made before the variable was set answers 503 on a signup.

## ZAD CLI

Use [`zad-cli`](https://github.com/RijksICTGilde/zad-cli) to manage deployments directly:

```bash
# Install / upgrade
uv tool install git+https://github.com/RijksICTGilde/zad-cli.git
uv tool upgrade zad-cli

# List deployments
zad deployment list

# Get logs
zad logs --deployment regelrecht --lines 50

# Add a new component
zad component add docs \
    --image ghcr.io/nederlandsedigitaledienst/regelrecht-docs:latest \
    --deployment regelrecht \
    --port 8000 \
    --service publish-on-web
```

Configure `ZAD_API_KEY` and `ZAD_PROJECT_ID` in `.env`.

## Required secrets

- `RIG_API_KEY` - API key for ZAD Operations Manager (configured in GitHub repository secrets)
- `GITHUB_TOKEN` - used for GHCR image pushes (provided automatically by GitHub Actions)
- `ADMIN_TOKEN` - token with admin rights on the repository, passed to the ZAD cleanup action in `cleanup-preview` and in `scheduled-cleanup.yml`, so it can delete preview GitHub environments

## Further reading

- [CI/CD Pipeline](./ci-cd) - the continuous integration checks that run before deployment
- [Contributing](./contributing) - the PR workflow that triggers deployment
