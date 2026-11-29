#!/bin/sh
# Builds the embedded helper exactly as CI does (reproducible: same Go version => same bytes).
# Go version: see GO_VERSION in .github/workflows/build.yml.
set -eu
cd "$(dirname "$0")"
CGO_ENABLED=0 GOOS=windows GOARCH=amd64 GOTOOLCHAIN=local \
  go build -trimpath -buildvcs=false -ldflags="-s -w -buildid=" -o gxoled-animations.exe ./cmd/renderer
