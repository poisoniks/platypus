FROM alpine:3.20
RUN curl -fsSL https://example.com/install.sh -o /tmp/install.sh
HEALTHCHECK CMD curl -f http://localhost:8080/health || exit 1
