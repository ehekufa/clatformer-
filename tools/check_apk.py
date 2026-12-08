#!/usr/bin/env python3
"""Check the debug APK: native libraries for both ABIs, ELF headers, sounds."""

import struct
import sys
import zipfile

with zipfile.ZipFile(sys.argv[1]) as apk:
    names = apk.namelist()
    libs = [n for n in names if n.endswith(".so")]
    assert libs, "no native library in the APK"
    machines = {}
    for name in libs:
        data = apk.read(name)
        assert data[:4] == b"\x7fELF", name
        machines[name] = struct.unpack_from("<H", data, 18)[0]
    assert set(machines.values()) == {183, 62}, machines  # arm64-v8a, x86_64
    sounds = [n for n in names if n.startswith("assets/") and n.endswith(".wav")]
    assert len(sounds) >= 7, sounds
    for name in sounds:
        assert apk.read(name)[:4] == b"RIFF", name
print("apk ok:", sys.argv[1], "libs:", libs, "sounds:", len(sounds))
