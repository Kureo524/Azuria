#!/usr/bin/env bash
# Série de bancs, ordre alterné entre les stacks. Usage : shared/run-bench.sh <dossier de sortie> <exécutions>
# Prérequis : les trois scènes compilées (qt/build.cmd, cargo build --release dans slint/ et native/).
set -u
here="$(cd "$(dirname "$0")/.." && pwd)"
out="$1"; runs="${2:-10}"
mkdir -p "$out"
export PATH="/c/Qt/6.10.3/msvc2022_64/bin:$PATH"
for i in $(seq 1 "$runs"); do
  # Ordre tournant : chaque stack passe tour à tour en premier.
  set -- qt slint-skia-software native
  for r in $(seq 2 "$i"); do set -- "$2" "$3" "$1"; done
  # Configurations d'appoint, moins de passages : Slint femtovg (images observables) et Slint Skia-D3D.
  extra=""
  [ "$i" -le 3 ] && extra="slint-femtovg"
  [ "$i" -le 2 ] && extra="$extra slint-skia"
  for stack in "$@" $extra; do
    case $stack in
      qt) "$here/qt/out/s1b-qt.exe" --bench "$out/qt-$i.json" ;;
      slint-skia-software) S1B_RENDERER=skia-software "$here/slint/target/release/s1b-slint.exe" --bench "$out/$stack-$i.json" ;;
      native) "$here/native/target/release/s1b-native.exe" --bench "$out/native-$i.json" ;;
      # femtovg : transparence noire (non viable), mais le seul moteur Slint dont les images sont observables.
      slint-femtovg) S1B_RENDERER=femtovg "$here/slint/target/release/s1b-slint.exe" --bench "$out/$stack-$i.json" ;;
      slint-skia) S1B_RENDERER=skia "$here/slint/target/release/s1b-slint.exe" --bench "$out/$stack-$i.json" ;;
    esac
    echo "$(date +%H:%M:%S) $stack run $i exit=$?"
    sleep 5
  done
done
