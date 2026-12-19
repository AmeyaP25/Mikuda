#!/bin/sh
# Builds target/whisper/whisper-server for Apple chips and Intel, from
# whisper.cpp's own source (MIT). Its makers offer no ready one for the Mac.
# Needs git and cmake. Does nothing when it was built already.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
# b5907, the same version as on Windows. Git checks the files by this name.
commit=5eaee0cc9024eb9e9a99469199920c8b7f5cb9ec
out=$root/target/whisper
source=$out/source-$commit
done=$out/built-$commit
[ -f "$done" ] && [ -x "$out/whisper-server" ] && exit 0

cmake=$(command -v cmake || true)
[ -n "$cmake" ] || cmake=$out/tools/bin/cmake
if [ ! -x "$cmake" ]; then
  echo "cmake is missing. Install it: brew install cmake" >&2
  exit 1
fi

if [ ! -f "$source/CMakeLists.txt" ]; then
  mkdir -p "$source"
  git -C "$source" init -q
  git -C "$source" fetch -q --depth 1 https://github.com/ggml-org/whisper.cpp "$commit"
  git -C "$source" checkout -q FETCH_HEAD
fi
[ "$(git -C "$source" rev-parse HEAD)" = "$commit" ]

# One program with nothing beside it, for every Mac that runs macOS 14.
build() {
  chip=$1
  shift
  "$cmake" -S "$source" -B "$out/$chip" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$chip" -DCMAKE_SYSTEM_NAME=Darwin \
    -DCMAKE_SYSTEM_PROCESSOR="$chip" -DCMAKE_OSX_DEPLOYMENT_TARGET=14.0 \
    -DBUILD_SHARED_LIBS=OFF -DWHISPER_BUILD_TESTS=OFF \
    -DGGML_NATIVE=OFF -DGGML_METAL=OFF -DGGML_OPENMP=OFF "$@" >/dev/null
  "$cmake" --build "$out/$chip" --target whisper-server -j "$(sysctl -n hw.ncpu)"
}
build arm64 -DGGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16
# Every Intel Mac that runs macOS 14 has these.
build x86_64 -DGGML_SSE42=ON -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON \
  -DGGML_F16C=ON -DGGML_BMI2=ON
lipo -create -output "$out/whisper-server" \
  "$out/arm64/bin/whisper-server" "$out/x86_64/bin/whisper-server"
strip "$out/whisper-server"
codesign --force --sign - "$out/whisper-server"
touch "$done"
