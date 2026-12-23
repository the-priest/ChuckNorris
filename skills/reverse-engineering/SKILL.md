---
name: reverse-engineering
description: Work out an undocumented file format, protocol or program for one's own data, repair or compatibility. Use to read files of dead programs, talk to a device, or see what a program does.
license: MIT
metadata:
  title: Working out unknown files
  group: code
  credit: Chuck
  hint: unknown formats, protocols, binaries
  when: file format/binary format/protocol/binary/firmware + figure out/reverse engineer/unknown/undocumented/decode/parse this/work out, reverse engineer/reverse engineering/ghidra/disassemble/decompile, what does this + exe do/binary do/program do/dll do
---

# Working out the unknown

Fine: getting at one's own data, making something compatible, repair, checking a suspicious file, puzzles and CTFs. Not here: breaking copy protection, cheating in others' games, getting into systems or accounts of other people. Unknown programs are **looked at, not started**; if they must run, then in a virtual machine without network and shared folders.

## Is it known already?

`file x`, `binwalk x`, `strings -n 6 x | head -100`, `xxd x | head -40`, `exiftool x`, `trid`. ```search``` the first bytes ("magic number 4D 5A 90"), the name of the program with "file format", "kaitai", "010 template", "wireshark dissector". Somebody has often done it.

`ent x`, or binwalk's entropy: near 8 bits per byte means compressed or encrypted. Look for zlib (`78 9c`, `78 01`, `78 da`), gzip (`1f 8b`), ZIP (`PK`), zstd (`28 b5 2f fd`), LZMA, SQLite, protobuf (`protoc --decode_raw`).

## A file format

1. **Get pairs**: files of which you know what is in them, differing in *one* thing. If the program still runs, make them: empty, one entry, two, name "AAAA", number 1, 2, 256.
2. Compare: `cmp -l a b`, `diff <(xxd a) <(xxd b)`. What changed, and what else (length, checksum, date)?
3. Read it as: head (magic, version, count, offsets) › table › records. Numbers little or big endian, 16, 32, 64 bits; floats (`00 00 80 3f` = 1.0); text with length in front or 0 at the end; dates as seconds since 1970, days since 1899-12-30, FILETIME.
4. A number equal to the file's size, or the size minus something: that's a length. Numbers that rise steadily: offsets.
5. Checksum at the end: CRC32 over what? `reveng` finds the parameters.
6. Write down what you know at once, as a parser that *complains about everything it doesn't expect*. Kaitai Struct (`.ksy`) or a Python script with `struct`.
7. Test on all files there are. Those that fail teach you the most.

Proof: write a file back, byte for byte the same; then change one thing and let the original program open it.

## A protocol

HTTP: `mitmproxy`, the browser's network tab. Devices: Wireshark (`usbmon`, Bluetooth HCI log from Android), a logic analyser. Do one thing, record it, do it again: what stays the same, what counts up?

## A program

`strings`, imports (`objdump -p`, `rabin2 -i`), then **Ghidra**: start at the text of an error message and go to who uses it. .NET: ILSpy (nearly source code). Java, Android: jadx. Python packed: `pyinstxtractor`. While running, in the VM: `strace -f -e trace=file,network`, `ltrace`, `gdb`.

For something suspicious: its hash (not the file) on VirusTotal, `capa`, addresses and paths in it. Say what it *would* do, with the evidence, and what you couldn't clear up.

## Hand over

A description of the format with offsets, types, meaning and "unknown"; the tool that reads it; their data in an open format (CSV, JSON, SQLite). Say which fields are certain and which are guessed.
