#!/usr/bin/env bash
# Публикация пакетов в AUR (Arch User Repository).
#
# Использование (нужен аккаунт AUR и SSH-ключ, добавленный в профиль AUR):
#
#   export AUR_SSH_PRIVATE_KEY="$(cat ~/.ssh/id_ed25519)"
#   ./scripts/aur-push.sh
#
# В GitHub Actions тот же скрипт вызывается из workflow «AUR», если задан
# секрет AUR_SSH_PRIVATE_KEY.

set -euo pipefail

: "${AUR_SSH_PRIVATE_KEY:?задайте AUR_SSH_PRIVATE_KEY (приватный ключ AUR)}"

PKGS=(zerotier-gui zerotier-gui-bin)
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "=== настройка SSH для aur.archlinux.org"
mkdir -p "$HOME/.ssh"
chmod 700 "$HOME/.ssh"
KEY="$HOME/.ssh/id_aur_ed25519"
printf '%s\n' "$AUR_SSH_PRIVATE_KEY" >"$KEY"
chmod 600 "$KEY"
ssh-keyscan -H aur.archlinux.org >>"$HOME/.ssh/known_hosts" 2>/dev/null

export GIT_SSH_COMMAND="ssh -i $KEY -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"

for pkg in "${PKGS[@]}"; do
    echo "=== $pkg"
    work="$(mktemp -d)"
    if ! git clone --depth 1 "ssh://aur@aur.archlinux.org/$pkg.git" "$work/$pkg" 2>/dev/null; then
        echo "    репозитория ещё нет — создаём локально"
        mkdir -p "$work/$pkg"
        git -C "$work/$pkg" init -q -b master
        git -C "$work/$pkg" remote add origin "ssh://aur@aur.archlinux.org/$pkg.git"
    fi

    # Копируем всё содержимое AUR-каталога (PKGBUILD, .SRCINFO, .install, .desktop, LICENSE).
    find "$work/$pkg" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
    cp -a "$ROOT/packaging/aur/$pkg/." "$work/$pkg/"

    git -C "$work/$pkg" add -A
    if git -C "$work/$pkg" diff --cached --quiet; then
        echo "    изменений нет"
        rm -rf "$work"
        continue
    fi

    pkgver="$(sed -n 's/^pkgver=//p' "$ROOT/packaging/aur/$pkg/PKGBUILD")"
    git -C "$work/$pkg" -c user.name="ZeroTier GUI" \
        -c user.email="noreply@github.com" \
        commit -q -m "update to $pkgver"
    git -C "$work/$pkg" push origin master
    echo "    отправлено: https://aur.archlinux.org/packages/$pkg"
    rm -rf "$work"
done
