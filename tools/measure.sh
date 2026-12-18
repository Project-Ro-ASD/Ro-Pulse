#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Bir sürecin belleğini (RSS, PSS, özel) ve CPU tüketimini ölçer.
#
#   tools/measure.sh <pid> [süre-sn]
#
# Bellek /proc/<pid>/smaps_rollup'tan okunur. PSS paylaşılan kitaplıkları paylaşanlar arasında böler;
# "özel" (USS) yalnız bu sürecin sayfalarıdır. CPU, verilen süre boyunca harcanan kullanıcı + çekirdek
# zamanıdır (yüzde, tek çekirdeğe göre).
set -euo pipefail

pid=${1:?kullanım: measure.sh <pid> [süre-sn]}
secs=${2:-10}
[ -r "/proc/$pid/smaps_rollup" ] || { echo "süreç yok ya da okunamıyor: $pid" >&2; exit 1; }

# "kirli özel" (Private_Dirty) geri alınamayan, yalnız bu sürecin belleğidir (yığın, GPU tamponları...).
# "temiz özel" çoğunlukla programın kendi kodu: diskten okunur, bellek sıkışınca atılabilir.
mem() {
    awk '/^Rss:/{r=$2} /^Pss:/{p=$2} /^Private_Clean:/{pc=$2} /^Private_Dirty:/{pd=$2}
         END{printf "RSS %.1f MiB  PSS %.1f MiB  kirli özel %.1f MiB  temiz özel %.1f MiB\n", r/1024, p/1024, pd/1024, pc/1024}' \
        "/proc/$pid/smaps_rollup"
}

cpu_ticks() { awk '{print $14 + $15}' "/proc/$pid/stat"; }

hz=$(getconf CLK_TCK)
t0=$(cpu_ticks)
sleep "$secs"
t1=$(cpu_ticks)
threads=$(awk '/^Threads:/{print $2}' "/proc/$pid/status")

echo "$(date -Iseconds)  pid $pid  $(mem)"
awk -v a="$t0" -v b="$t1" -v hz="$hz" -v s="$secs" -v th="$threads" \
    'BEGIN{printf "CPU %.2f%% (%d sn içinde %.2f sn)  iş parçacığı %d\n", (b-a)/hz/s*100, s, (b-a)/hz, th}'
