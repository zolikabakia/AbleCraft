#!/bin/sh
# CI: the Linux system libraries AbleCraft builds against (every Linux job of build.yml and review.yml),
# and Mesa's EGL and GLX with Xvfb for the real OpenGL tests (glkeep::real_gl_tests, #727).
set -e
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libasound2-dev libgtk-3-dev \
  libx11-dev libxcb1-dev libxkbcommon-dev libxcursor-dev libxrandr-dev libxi-dev \
  libwayland-dev libgl1-mesa-dev libfontconfig1-dev libudev-dev \
  libegl1 libegl-mesa0 libgl1-mesa-dri libglx-mesa0 xvfb
