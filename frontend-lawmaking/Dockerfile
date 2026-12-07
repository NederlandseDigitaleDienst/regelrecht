# Stage 1: Build (npm workspace root — builds the frontend-lawmaking workspace)
FROM node:24-alpine@sha256:01743339035a5c3c11a373cd7c83aeab6ed1457b55da6a69e014a95ac4e4700b AS builder
WORKDIR /app
# Workspace manifests first so `npm ci` is cached independently of source.
COPY package.json package-lock.json .npmrc ./
COPY packages/frontend-shared/package.json packages/frontend-shared/
COPY frontend/package.json frontend/
COPY frontend-lawmaking/package.json frontend-lawmaking/
COPY frontend-demo/package.json frontend-demo/
COPY frontend-poc-portal/package.json frontend-poc-portal/
# --ignore-scripts: een gekaapte release mag zijn install-hooks hier niet
# draaien; de build eronder heeft ze niet nodig.
RUN npm ci --ignore-scripts
# Source: the shared package + this frontend.
COPY packages/frontend-shared/ packages/frontend-shared/
COPY frontend-lawmaking/ frontend-lawmaking/
RUN npm run build -w frontend-lawmaking

# Stage 2: Production (unprivileged nginx for Kubernetes/OpenShift)
FROM nginx/nginx-unprivileged:1.30.7-alpine@sha256:0c53a1f2890c3526bfd201440f0fd3970e5b78f80630f58284aad0d34b5ec7bd
COPY frontend-lawmaking/nginx.conf /etc/nginx/conf.d/default.conf
COPY deploy/nginx/security-headers.conf /etc/nginx/security-headers.conf
COPY --from=builder /app/frontend-lawmaking/dist /usr/share/nginx/html
EXPOSE 8000
CMD ["nginx", "-g", "daemon off;"]
