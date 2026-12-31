# syntax=docker/dockerfile:1
# The postext command line as a container image (#1963):
#   ghcr.io/drnachio/postext:<version>        the executable on Debian slim
#   ghcr.io/drnachio/postext:<version>-fonts  plus open families in the font
#                                             cache, so books build --offline
#   ghcr.io/drnachio/postext:<version>-verapdf  plus veraPDF, for --validate
#
# Built by .github/workflows/release.yml from the release's own Linux
# executables (bin/postext-linux-x64, bin/postext-linux-arm64), for
# linux/amd64 and linux/arm64:
#
#   docker buildx build --platform linux/amd64,linux/arm64 \
#     -f packages/postext-cli/docker/Dockerfile --target base packages/postext-cli
#
# Run: docker run --rm -v "$PWD:/work" ghcr.io/drnachio/postext pdf book/ -o book.pdf

ARG DEBIAN=debian:bookworm-slim

FROM ${DEBIAN} AS base
ARG TARGETARCH
ARG VERSION=dev
LABEL org.opencontainers.image.title="postext" \
      org.opencontainers.image.description="Postext command line: typesets Markdown books into PDF, EPUB, HTML, Word and InDesign" \
      org.opencontainers.image.source="https://github.com/drnachio/postext" \
      org.opencontainers.image.url="https://postext.dev" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.version="${VERSION}"
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/*
# A COPY followed by rm leaves both architectures in a downloadable layer.
RUN --mount=type=bind,source=bin,target=/tmp/bin,ro \
    case "${TARGETARCH}" in \
      amd64) f=postext-linux-x64 ;; \
      arm64) f=postext-linux-arm64 ;; \
      *) echo "unsupported architecture ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
 && install -m 0755 "/tmp/bin/$f" /usr/local/bin/postext \
 && useradd --create-home --uid 1000 postext \
 && mkdir -p /work /cache \
 && chown postext:postext /work /cache
ENV POSTEXT_CACHE_DIR=/cache
USER postext
WORKDIR /work
VOLUME ["/cache"]
ENTRYPOINT ["postext"]
CMD ["--help"]

# Open families in the cache: the faces a book is most likely to name, and
# the ones the Postext guide and Cookbook use. Fetched at build time; the
# image then needs no network to lay books out (--offline).
FROM base AS fonts
ARG FONTS="EB Garamond;Source Serif 4;Source Sans 3;Source Code Pro;Libre Baskerville;Crimson Pro;Lora;Merriweather;Literata;Inter;Open Sans;Roboto;Roboto Slab;Noto Serif;Noto Sans;IBM Plex Serif;IBM Plex Sans;IBM Plex Mono;JetBrains Mono;Atkinson Hyperlegible Next;Public Sans;Fraunces;Playfair Display;Cormorant Garamond"
RUN IFS=';' && set -- $FONTS && postext fonts "$@" --weights 300,400,500,600,700,800 -q
# Check the populated cache in a new container with no network or mounts.
# python3 -B rust/migration/cli-cache.py --image postext-proof:fonts

# veraPDF for `postext pdf --validate` (PDF/A and PDF/UA, #1962).
FROM base AS verapdf
ARG VERAPDF_URL=https://software.verapdf.org/rel/1.28/verapdf-greenfield-1.28.2-installer.zip
USER root
RUN apt-get update \
 && apt-get install -y --no-install-recommends default-jre-headless curl unzip \
 && mkdir -p /tmp/verapdf && cd /tmp/verapdf \
 && curl -fsSL -o installer.zip "$VERAPDF_URL" \
 && unzip -q installer.zip \
 && java -DINSTALL_PATH=/opt/verapdf -jar "$(find . -name 'verapdf-izpack-installer-*.jar' | head -1)" -options-system \
 && ln -s /opt/verapdf/verapdf /usr/local/bin/verapdf \
 && cd / && rm -rf /tmp/verapdf \
 && apt-get purge -y curl unzip && apt-get autoremove -y \
 && rm -rf /var/lib/apt/lists/*
USER postext
