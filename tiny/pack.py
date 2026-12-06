"""Package OBS Tiny from the official OBS Windows ZIP and the Rust recorder."""
import argparse
import hashlib
from pathlib import Path, PurePosixPath
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

HERE = Path(__file__).resolve().parent
UPSTREAM_SHA = "18a68c325adbda6f6082d5281021a8d1e35a6432842800618e8690b71925c107"
COMMON = {"obs-x264", "obs-qsv11", "obs-ffmpeg", "win-wasapi", "win-capture", "image-source"}
CLASSIC = COMMON | {"obs-outputs", "obs-transitions", "obs-filters", "obs-text", "rtmp-services", "win-dshow"}
RUST_BIN = {"obs.dll", "obs-ffmpeg-mux.exe", "obs-qsv-test.exe", "libobs-d3d11.dll", "libobs-winrt.dll",
            "libcurl.dll", "w32-pthreads.dll", "libx264-164.dll", "librist.dll", "srt.dll", "zlib.dll",
            "avcodec-62.dll", "avformat-62.dll", "avdevice-62.dll", "avfilter-11.dll", "avutil-60.dll",
            "swscale-9.dll", "swresample-6.dll"}

def keep(name, classic):
    p = PurePosixPath(name)
    if name.endswith("/") or p.suffix == ".pdb":
        return False
    if "locale" in p.parts and p.suffix == ".ini" and p.stem not in {"ru-RU", "en-US"}:
        return False
    if p.parts[0] == "core":
        return p.parts[1] in (CLASSIC if classic else COMMON)
    if name.startswith("data/libobs/") or name.startswith("data/obs-studio/license/"):
        return True
    if classic:
        if name.startswith("bin/64bit/"):
            return p.name not in {"obs-amf-test.exe", "obs-nvenc-test.exe", "datachannel.dll",
                                  "obs-scripting.dll", "lua51.dll", "qminimal.dll"}
        return name.startswith("data/obs-studio/")
    return p.parent == PurePosixPath("bin/64bit") and p.name in RUST_BIN

def put(archive, name, data):
    info = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
    info.compress_type = ZIP_DEFLATED
    info.external_attr = 0o100644 << 16
    archive.writestr(info, data, compresslevel=9)

def package(upstream, exe, core, out, edition):
    classic = edition == "Classic"
    target = out / f"OBS-Tiny-1.0-{edition}-Windows-x64.zip"
    app = "obs64.exe" if classic else "obs-tiny.exe"
    launcher = (f'@echo off\r\ncd /d "%~dp0bin\\64bit" || exit /b 1\r\nstart "" "{app}" %*\r\n')
    with ZipFile(upstream) as src, ZipFile(target, "w") as archive:
        for name in sorted(src.namelist()):
            if keep(name, classic):
                data = core.read_bytes() if classic and name == "bin/64bit/obs.dll" else src.read(name)
                if name == "data/obs-studio/locale.ini":
                    data = b"[en-US]\nName=English\n\n[ru-RU]\nName=Russian\n"
                put(archive, name, data)
        put(archive, f"OBS Tiny {edition}.cmd", launcher.encode("ascii"))
        put(archive, "README.txt", (HERE / "USAGE.txt").read_bytes())
        put(archive, "COPYING.txt", (HERE.parent / "COPYING").read_bytes())
        put(archive, "LICENSE-lobe-icons.txt", (HERE / "art/LICENSE-lobe-icons").read_bytes())
        if classic:
            put(archive, "portable_mode.txt", b"")
            files = {"classic/user.ini": "config/obs-studio/user.ini", "classic/global.ini": "config/obs-studio/global.ini",
                     "classic/basic.ini": "config/obs-studio/basic/profiles/Tiny468/basic.ini",
                     "classic/Tiny.json": "config/obs-studio/basic/scenes/Tiny.json",
                     "classic/Tiny.ovt": "data/obs-studio/themes/Tiny.ovt", "art/dock.png": "data/obs-studio/themes/Tiny/dock.png"}
        else:
            put(archive, "bin/64bit/obs-tiny.exe", exe.read_bytes())
            files = {"rust/THIRD-PARTY.txt": "LICENSE-Rust-dependencies.txt"}
        for local, dest in files.items():
            put(archive, dest, (HERE / local).read_bytes())
    print(target.name, target.stat().st_size)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("rust_exe", type=Path)
    parser.add_argument("classic_core", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.upstream.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != UPSTREAM_SHA:
            parser.error("Expected the official OBS Studio 33.0.3 Windows x64 ZIP")
    args.output.mkdir(parents=True, exist_ok=True)
    for edition in ["Classic", "Rust"]:
        package(args.upstream, args.rust_exe, args.classic_core, args.output, edition)

if __name__ == "__main__":
    main()
