#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
mkdir -p /config/log /config/cache
cp /defaults/version.txt /config/cache/version.txt
[ -e /config/config.ini ] || cp /defaults/config.ini /config/config.ini
exec /lsiopy/bin/python3 /app/lazylibrarian/LazyLibrarian.py --datadir /config --nolaunch
