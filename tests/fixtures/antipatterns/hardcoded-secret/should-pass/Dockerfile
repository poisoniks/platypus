FROM node:22-alpine
ENV NODE_ENV=production
ENV PORT=8080
ARG BUILD_SHA=dev
COPY . /app
HEALTHCHECK CMD wget -qO- http://localhost:8080/healthz || exit 1
CMD ["node", "dist/server.js"]
