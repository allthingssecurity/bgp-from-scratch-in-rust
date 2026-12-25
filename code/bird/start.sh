#!/bin/sh
# Starts BIRD in a container. Only this computer can reach it, at door 1790.
cd "$(dirname "$0")" || exit 1
exec docker run --rm --name signpost-bird -p 127.0.0.1:1790:179 \
    -v "$PWD/bird.conf:/etc/bird.conf:ro" alpine:3 \
    sh -c 'apk add -q bird && exec bird -f -c /etc/bird.conf'
