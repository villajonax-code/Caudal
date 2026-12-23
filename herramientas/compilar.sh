#!/bin/bash
# Compila Caudal y deja cada biblioteca en proyecto/addons/caudal/bin/.
#   herramientas/compilar.sh linux windows android
# Android pide ANDROID_NDK_HOME (NDK r27c). Windows, desde Linux, pide mingw-w64.
set -euo pipefail
RAIZ=$(cd "$(dirname "$0")/.." && pwd)
BIN="$RAIZ/proyecto/addons/caudal/bin"
mkdir -p "$BIN"
cd "$RAIZ/rust"
# Así las rutas de tu máquina no quedan adentro del binario.
RUTAS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$RAIZ=caudal"

poner() { # se cambia de una vez: pisar una biblioteca en uso cierra Godot
	cp "$1" "$BIN/$2.nuevo"
	mv -f "$BIN/$2.nuevo" "$BIN/$2"
	echo "listo: $2"
}

for que in "${@:-linux}"; do
	case $que in
	linux)
		RUSTFLAGS="$RUTAS" cargo build --release --locked -p caudal --target x86_64-unknown-linux-gnu
		poner target/x86_64-unknown-linux-gnu/release/libcaudal.so libcaudal.linux.x86_64.so ;;
	windows)
		RUSTFLAGS="$RUTAS" cargo build --release --locked -p caudal --target x86_64-pc-windows-gnu
		poner target/x86_64-pc-windows-gnu/release/caudal.dll caudal.windows.x86_64.dll ;;
	android)
		: "${ANDROID_NDK_HOME:?Falta ANDROID_NDK_HOME}"
		NDK_BIN=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
		CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android24-clang" \
			RUSTFLAGS="$RUTAS -C link-arg=-Wl,-z,max-page-size=16384" \
			cargo build --release --locked -p caudal --target aarch64-linux-android
		poner target/aarch64-linux-android/release/libcaudal.so libcaudal.android.arm64.so ;;
	*) echo "No conozco '$que': linux, windows o android" >&2; exit 1 ;;
	esac
done
