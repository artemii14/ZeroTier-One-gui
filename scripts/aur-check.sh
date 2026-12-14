#!/usr/bin/env bash
# Проверка AUR-пакетов внутри контейнера Arch Linux.
#
# Скрипт рассчитан на запуск от root в чистом `archlinux:latest`
# (так его вызывает .github/workflows/aur.yml), но годится и локально:
#
#   docker run --rm -v "$PWD:/src:ro" archlinux:latest bash /src/scripts/aur-check.sh
#
# Что делает:
#   1. ставит base-devel/rust/sudo и создаёт непривилегированного `builder`
#      (makepkg запрещено запускать от root);
#   2. сверяет .SRCINFO с PKGBUILD (AUR принимает только актуальный .SRCINFO);
#   3. собирает пакет из исходников через `makepkg -s` — заодно проверяет, что
#      зависимость `zerotier-one` реально ставится из официальных репозиториев;
#   4. скачивает ассет для `zerotier-gui-bin` (`makepkg --nobuild`);
#   5. печатает `BIN_SHA256=<sha256>` — эту строку workflow сравнивает с PKGBUILD.

set -euo pipefail

SRC=/src
BUILD=/build
PKGS=("zerotier-gui" "zerotier-gui-bin")

echo "=== подготовка контейнера"
pacman -Syu --noconfirm --needed base-devel git rust sudo >/dev/null

if ! id builder >/dev/null 2>&1; then
    useradd -m builder
    echo "builder ALL=(ALL) NOPASSWD: ALL" >/etc/sudoers.d/builder
    chmod 0440 /etc/sudoers.d/builder
fi

rm -rf "$BUILD"
cp -r "$SRC" "$BUILD"
chown -R builder: "$BUILD"

echo "=== .SRCINFO: сверяем с PKGBUILD"
for pkg in "${PKGS[@]}"; do
    dir="$BUILD/packaging/aur/$pkg"
    su builder -c "cd '$dir' && makepkg --printsrcinfo" >"/tmp/$pkg.SRCINFO"
    if ! diff -u "$dir/.SRCINFO" "/tmp/$pkg.SRCINFO"; then
        echo "!!! .SRCINFO пакета $pkg не совпадает с PKGBUILD." >&2
        echo "!!! Актуальный .SRCINFO — в диффе выше (строки с '+')." >&2
        exit 3
    fi
    echo "ok: $pkg/.SRCINFO"
done

echo "=== makepkg -s: сборка zerotier-gui из исходников"
su builder -c "cd '$BUILD/packaging/aur/zerotier-gui' && makepkg -s --noconfirm"

echo "=== makepkg --nobuild: скачивание ассета для zerotier-gui-bin"
su builder -c "cd '$BUILD/packaging/aur/zerotier-gui-bin' && makepkg --nobuild --noconfirm"

asset="$(ls "$BUILD"/packaging/aur/zerotier-gui-bin/*.tar.gz 2>/dev/null | head -1)"
if [ -z "${asset:-}" ]; then
    echo "!!! не удалось скачать ассет релиза для zerotier-gui-bin" >&2
    exit 4
fi

echo "=== содержимое пакетов"
su builder -c "cd '$BUILD/packaging/aur/zerotier-gui' && makepkg --packagelist" || true
echo "BIN_SHA256=$(sha256sum "$asset" | cut -d' ' -f1)"
