#!/bin/sh
# Benchmarks the Falcon app on an Android phone with the benchmark that Falcon has built in.
# It runs on a PC with adb, or on the phone itself in Termux. README.md says how to set it up.
#
#   sh falcon-phone.sh ["World name"] [seconds]
#
# The world has to be there already, and Falcon has to be signed in. Nothing in the world is saved.
set -u

world=${1:-New World}
seconds=${2:-40}
app=xyz.literaluu.falcon
files=/sdcard/Android/data/$app/files
adb=${ADB:-adb}

say() { printf '%s\n' "$*"; }
die() { say "$*" >&2; exit 1; }

case $world in *"'"* | *'\'*) die "Give the world a name without ' and \\ first." ;; esac
case $seconds in '' | *[!0-9]* | 0*) die "The seconds have to be a whole number." ;; esac
command -v "$adb" >/dev/null || die "adb is missing. In Termux: pkg install android-tools"

phones=$("$adb" devices | awk 'NR > 1 && $2 == "device"' | wc -l)
[ "$phones" -ge 1 ] || die "No phone is connected. README.md says how to connect it, also from Termux."
[ "$phones" -eq 1 ] || [ -n "${ANDROID_SERIAL:-}" ] || die "More than one phone is connected. Say which: ANDROID_SERIAL=... sh falcon-phone.sh (adb devices lists them)"
"$adb" shell pm path $app </dev/null | grep -q package: || die "Falcon ($app) is not on this phone."

results=falcon-phone-$(date +%Y%m%d-%H%M%S).txt
# A file that is left would make the next game a benchmark too.
trap '"$adb" shell rm -f "$files/bench.txt" </dev/null >/dev/null 2>&1' EXIT
trap 'exit 130' INT TERM

heat() {
    "$adb" shell dumpsys battery </dev/null | tr -d '\r' | awk '/temperature:/ { printf "%.1f C", $2 / 10 } /level:/ { printf "%s%% ", $2 }'
}

# The numbers of one run, from Falcon's own report.
table() {
    awk -v name="$1" -v before="$2" -v after="$3" '
        function after_word(word,    n, i, w) {
            n = split($0, w, /[ ,;]+/)
            for (i = 1; i < n; i++) if (w[i] == word) return w[i + 1]
            return 0
        }
        /render distance/ && /benchmark:/ { view = after_word("distance") }
        /frame time \(wall clock/ { avg = after_word("avg"); p99 = after_word("p99"); max = after_word("max") }
        /CPU work per frame/ { cpu = after_word("avg") }
        /GPU time of the world pass/ { gpu = after_word("avg") }
        /RAM \(working set\)/ { ram = after_word("peak") }
        END {
            if (avg <= 0) { print name ": no numbers came"; exit }
            printf "%-9s %4.0f FPS   worst 1%% under %4.0f FPS   slowest frame %4.0f%s ms\n", name, 1000 / avg, 1000 / p99, max, (max >= 200 ? "+" : "")
            printf "          processor %.1f ms, graphics %.1f ms a frame   memory %d MB   render distance %s\n", cpu, gpu, ram, view
            printf "          battery before %s, after %s\n", before, after
        }'
}

run() {
    name=$1 speed=$2
    say "$name: starting Falcon. Press Play on the phone and leave it alone."
    "$adb" shell am force-stop $app </dev/null
    start=$("$adb" shell "date '+%m-%d %H:%M:%S.000'" </dev/null | tr -d '\r')
    before=$(heat)
    "$adb" shell "mkdir -p $files && printf '%s\n' '$seconds $speed $world' FALCON_BENCH_WARMUP=8 > $files/bench.txt" </dev/null || die "The start file could not be written."
    "$adb" shell monkey -p $app -c android.intent.category.LAUNCHER 1 </dev/null >/dev/null 2>&1
    left=$((seconds + 300))
    while [ $left -gt 0 ]; do
        sleep "${STEP:-3}"
        left=$((left - 3))
        log=$("$adb" logcat -d -T "$start" -s 'falcon:*' </dev/null | tr -d '\r')
        case $log in
            *"worker time (jobs"* | *"no frames were measured"*) break ;;
            *"crash: "*) say "$name: Falcon crashed." | tee -a "$results"; printf '%s\n' "$log" | tail -30 >> "$results"; return ;;
        esac
    done
    [ $left -gt 0 ] || { say "$name: nothing came for too long. Is there a world called \"$world\"?" | tee -a "$results"; return; }
    printf '%s\n' "$log" | table "$name" "$before" "$(heat)" | tee -a "$results"
    printf '%s\n' "$log" | grep -A 12 'benchmark:' | sed 's/^.*falcon *: */    /' >> "$results.log"
}

say "$("$adb" shell getprop ro.product.manufacturer </dev/null | tr -d '\r') $("$adb" shell getprop ro.product.model </dev/null | tr -d '\r'), Android $("$adb" shell getprop ro.build.version.release </dev/null | tr -d '\r'), world \"$world\", $seconds seconds each" | tee "$results"
run Standing 0
run Walking 6
run Flying 22
say "The results are in $results"
[ ! -f "$results.log" ] || say "All that Falcon said is in $results.log"
