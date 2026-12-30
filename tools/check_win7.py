"""Check for known launcher regressions. Native startup still needs a Windows test."""
import argparse
from pathlib import Path
import pefile


def check(bits, path):
    errors = []
    with pefile.PE(str(path), fast_load=True) as pe:
        if pe.FILE_HEADER.Machine != {32: 0x14C, 64: 0x8664}[bits]:
            errors.append("wrong architecture")
        h = pe.OPTIONAL_HEADER
        if h.Subsystem != 2:
            errors.append("expected a Windows GUI executable")
        for field in ("OperatingSystem", "Subsystem"):
            version = tuple(getattr(h, p + field + "Version") for p in ("Major", "Minor"))
            if version != (6, 1):
                errors.append(f"{field} version {version} (expected 6.1)")
        pe.parse_data_directories(directories=[1, 13])
        for table in ("DIRECTORY_ENTRY_IMPORT", "DIRECTORY_ENTRY_DELAY_IMPORT"):
            for library in getattr(pe, table, []):
                name = library.dll.decode("ascii").lower()
                if name.startswith(("libunwind", "libgcc_s", "libwinpthread", "libc++",
                                    "libstdc++", "api-ms-win-crt-", "ucrtbase",
                                    "api-ms-win-core-synch-l1-2-", "bcryptprimitives")):
                    errors.append(name)
                for symbol in library.imports:
                    if symbol.name in {b"ProcessPrng", b"WaitOnAddress", b"WakeByAddressSingle",
                                       b"WakeByAddressAll", b"GetSystemTimePreciseAsFileTime",
                                       b"GetCurrentThreadStackLimits", b"GetDpiForWindow",
                                       b"SetThreadDescription", b"GetTempPath2W", b"CreateFile2"}:
                        errors.append(f"{name}!{symbol.name.decode('ascii')}")
    if errors:
        raise ValueError(f"{path}: " + ", ".join(errors))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bits", type=int, choices=(32, 64))
    parser.add_argument("file", type=Path)
    args = parser.parse_args()
    check(args.bits, args.file)
    print(f"Win{args.bits} launcher header and import checks passed")
