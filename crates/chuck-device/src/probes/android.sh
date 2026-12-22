echo "chuck-check|android"
g() { getprop "$1"; }
echo "os|Android $(g ro.build.version.release)|android|"; echo "model|$(g ro.product.manufacturer) $(g ro.product.model)"; echo "patch|$(g ro.build.version.security_patch)"
echo "uptime|$(cut -d. -f1 /proc/uptime 2>/dev/null)"
df -k /data 2>/dev/null | tail -1 | while read -r a b c d e f; do echo "disk|/data|$b|$c|$d|$a"; done
awk '/^MemTotal/{t=$2}/^MemAvailable/{a=$2}/^SwapTotal/{s=$2}/^SwapFree/{f=$2}END{print "mem|"t"|"a"|"s"|"f}' /proc/meminfo
dumpsys battery | while IFS=': ' read -r k v; do case "$k" in level) echo "phone-level|$v";; health) echo "phone-health|$v";; temperature) echo "phone-temp|$v";; esac; done
dumpsys battery | grep -iE 'cycle|state_of_health' | sed 's/^ */phone-battery|/'
echo "admb-wifi|$(settings get global adb_wifi_enabled)"
settings get secure enabled_accessibility_services | tr ':' '\n' | grep / | sed 's/^/accessibility|/'
settings get secure enabled_notification_listeners | tr ':' '\n' | grep / | sed 's/^/listener|/'
dumpsys device_policy 2>/dev/null | grep -oE 'admin=ComponentInfo\{[^}]*' | sed 's/.*{/admin|/' | sort -u
pm list packages -3 -i 2>/dev/null | grep -vE 'installer=(com.android.vending|com.google|com.sec|com.samsung|org.fdroid|com.amazon|com.xiaomi|com.huawei|com.aurora)' | sed 's/^package:/sideloaded|/;s/  installer=/|/' | head -30
echo "apps|$(pm list packages -3 2>/dev/null | wc -l)"; echo "locked|$(dumpsys trust 2>/dev/null | grep -oE 'deviceLocked=[01]' | head -1)"
echo "verity|$(g ro.boot.verifiedbootstate)"; echo "encrypted|$(g ro.crypto.state)"; echo "play-protect|$(settings get global package_verifier_user_consent)"
echo "end|"
