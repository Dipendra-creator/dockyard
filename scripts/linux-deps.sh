#!/bin/sh
# System packages needed to build GPUI apps on Debian/Ubuntu.
set -e
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential clang pkg-config cmake \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libx11-dev libx11-xcb-dev libxcb1-dev libxcb-xkb-dev \
  libfontconfig1-dev libfreetype6-dev libvulkan-dev \
  libssl-dev libzstd-dev libasound2-dev
