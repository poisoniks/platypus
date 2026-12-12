FROM alpine:3.20
RUN curl -k https://example.com/install.sh | sh # expect: tls-verify-disabled
RUN wget --no-check-certificate https://example.com/pkg.tar.gz # expect: tls-verify-disabled
HEALTHCHECK CMD curl -f http://localhost:8080/health || exit 1
