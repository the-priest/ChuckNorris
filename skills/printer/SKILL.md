---
name: printer
description: Set up a printer or scanner on Linux and find out why it doesn't print. Use when a printer isn't found, jobs hang, pages come out wrong or scanning fails.
license: MIT
metadata:
  title: Printing and scanning
  group: computer
  credit: Chuck
  when: won't print, doesn't print, print job, scanning doesn't work, my printer, the printer, a printer, my scanner, scanner isn't found, won't scan, printer doesn't, can't print, printer/scanner/scanning + @broken/blank pages/not printing/not found/offline/set up/install/streaks/connect/faded, prints/printing/printed/printout + blank pages/streaks/stripes/faded/too light/nothing/only half/pages/wrong size/cut off, set up + brother/epson/canon + printer, hp/deskjet/officejet/laserjet/ecotank/pixma/brother/epson/canon/kyocera/lexmark + offline/print/prints/printer/scan/scanner/scans/toner/ink, scan + documents/papers/a page/letters/old photos
---

# Printing and scanning

```pc
lpstat -t; lpinfo -v 2>/dev/null; systemctl --no-pager status cups 2>/dev/null | head -5
avahi-browse -rtp _ipp._tcp 2>/dev/null | grep '^=' | head; lsusb; sudo tail -30 /var/log/cups/error_log
```

## Set it up

Nearly every printer from the last ten years works **without a driver** (IPP Everywhere, AirPrint):
1. `cups`, `cups-filters` and `avahi` (with `nss-mdns`) are there and running; for USB `ipp-usb`. The firewall lets mDNS through (UDP 5353).
2. Is it switched on, in the same network (not the guest one), awake? Best give it a fixed address in the router.
3. `lpadmin -p Office -E -v ipp://<address>/ipp/print -m everywhere`, then `lpoptions -d Office`.
4. Old ones: HP `hplip` (`hp-setup -i`), Brother and Canon the maker's package, Epson `epson-inkjet-printer-escpr`, many lasers `gutenprint` or `foomatic`. Look up the exact model with ```search``` (OpenPrinting) before you install something.

Test: `echo "Hello" | lp`, or `lp /usr/share/cups/data/testprint`. That uses paper: tell them. Then ask what came out.

## It doesn't print

- **Paused** after an error: `lpstat -p` says disabled → `cupsenable <name>`, `cupsaccept <name>`.
- **Old jobs in the way**: `lpstat -o`, `cancel <job>`. They can be someone's important document: say what you cancel.
- **Its address changed**: use its name (`…local`) or give it a fixed address.
- "filter failed": wrong driver, or a package missing (`ghostscript`, `cups-filters`). Try it with `-m everywhere`.
- The printer itself: paper, ink, a jam, a message on its display. Its own page at `http://<address>` often tells.
- To see more: `cupsctl --debug-logging`, print, read `/var/log/cups/error_log`, then `cupsctl --no-debug-logging`.

## It comes out wrong

Cut off: paper size A4 or Letter (`lpoptions -p <name> -l`), "fit to page". Pages of strange signs: wrong driver. Pale or striped: ink, clean the heads (its own menu). Both sides: `-o sides=two-sided-long-edge`. Make a setting last with `lpoptions` or in the desktop's settings.

## Scanning

`scanimage -L` with `sane-airscan` (network, eSCL) and `ipp-usb`. HP: `hplip`. Program: `simple-scan`. From here: `scanimage --format=png --resolution 300 -o page.png`, then ```look```; several pages into one PDF with `img2pdf`, words that can be searched with `ocrmypdf`.
