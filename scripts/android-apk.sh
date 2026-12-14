#!/usr/bin/env bash
# Сборка APK через cargo-apk с проверкой окружения.
#
# Использование:
#   ./scripts/android-apk.sh            # release APK
#   ./scripts/android-apk.sh --debug    # debug APK
#   ./scripts/android-apk.sh run        # собрать, установить и запустить на устройстве

set -euo pipefail

TARGETS=(aarch64-linux-android armv7-linux-androideabi x86_64-linux-android)
MODE="build"
PROFILE_FLAG="--release"

for arg in "$@"; do
    case "$arg" in
        --debug) PROFILE_FLAG="" ;;
        run) MODE="run" ;;
        *) echo "Неизвестный аргумент: $arg" >&2; exit 2 ;;
    esac
done

die() {
    echo "Ошибка: $*" >&2
    exit 1
}

command -v cargo >/dev/null 2>&1 || die "не найден cargo (установите Rust: https://rustup.rs)"

if ! cargo apk --version >/dev/null 2>&1; then
    die "не найден cargo-apk. Установите: cargo install cargo-apk"
fi

if [[ -z "${ANDROID_HOME:-}" && -z "${ANDROID_SDK_ROOT:-}" ]]; then
    echo "Предупреждение: ANDROID_HOME/ANDROID_SDK_ROOT не заданы." >&2
fi

if [[ -z "${ANDROID_NDK_HOME:-}" && -z "${NDK_HOME:-}" ]]; then
    echo "Предупреждение: ANDROID_NDK_HOME/NDK_HOME не заданы — cargo-apk должен найти NDK сам." >&2
fi

installed="$(rustup target list --installed 2>/dev/null || true)"
for target in "${TARGETS[@]}"; do
    if ! grep -qx "$target" <<<"$installed"; then
        echo "Добавляю target $target…"
        rustup target add "$target"
    fi
done

echo "==> cargo apk $MODE $PROFILE_FLAG"
cargo apk "$MODE" $PROFILE_FLAG

if [[ "$MODE" == "build" ]]; then
    echo
    echo "Готово. APK лежит в target/${PROFILE_FLAG:+release/}apk/"
    echo "Установка: adb install -r target/…/apk/zerotier-gui.apk"
    echo "Не забудьте: adb reverse tcp:9993 tcp:9993 (см. docs/ANDROID.md)"
fi
