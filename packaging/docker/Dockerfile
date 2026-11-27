# The static tx0 binary on an empty image, for linux/amd64 and linux/arm64. The release
# workflow builds it from a context that holds the licenses and the binaries of the release
# archives as amd64/tx0 and arm64/tx0.
#
#   docker run --rm -v "$PWD":/src ghcr.io/tx0io/tx0 check
FROM scratch
ARG TARGETARCH
ARG VERSION
LABEL org.opencontainers.image.title="tx0" \
      org.opencontainers.image.description="A static analyzer for code quality and security, for editors, CI and coding agents" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.url="https://tx0.io" \
      org.opencontainers.image.source="https://github.com/tx0io/tx0" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"
COPY LICENSE-MIT LICENSE-APACHE /usr/share/doc/tx0/
COPY ${TARGETARCH}/tx0 /usr/local/bin/tx0
# Without HOME the cache would land in the mounted tree; keep it inside the container.
ENV TX0_CACHE=/var/cache/tx0
WORKDIR /src
ENTRYPOINT ["/usr/local/bin/tx0"]
CMD ["help"]
