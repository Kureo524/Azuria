#!/usr/bin/env bash
# Série de bancs, ordre alterné entre les stacks. Usage : shared/run-bench.sh <dossier de sortie> <exécutions>
# Prérequis : les trois scènes compilées (qt/build.cmd, cargo build --release dans slint/ et native/).
set -u
here="$(cd "$(dirname "$0")/.." && pwd)"
out="$1"; runs="${2:-5}"
mkdir -p "$out"
export PATH="/c/Qt/6.10.3/msvc2022_64/bin:$PATH"
for i in $(seq 1 "$runs"); do
  for stack in qt slint-skia-software native; do
    case $stack in
      qt) "$here/qt/out/s1b-qt.exe" --bench "$out/qt-$i.json" ;;
      slint-skia-software) S1B_RENDERER=skia-software "$here/slint/target/release/s1b-slint.exe" --bench "$out/$stack-$i.json" ;;
      native) "$here/native/target/release/s1b-native.exe" --bench "$out/native-$i.json" ;;
    esac
    echo "$(date +%H:%M:%S) $stack run $i exit=$?"
    sleep 5
  done
  if [ "$i" -le 2 ]; then
    S1B_RENDERER=skia "$here/slint/target/release/s1b-slint.exe" --bench "$out/slint-skia-$i.json"
    echo "$(date +%H:%M:%S) slint-skia run $i exit=$?"
    sleep 5
  fi
done
