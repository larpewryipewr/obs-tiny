"""Cross-build Classic's libobs with its compiled-in list of packaged modules."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import re
import subprocess
from pack import CLASSIC

p = argparse.ArgumentParser(description=__doc__)
for name in ["sdk", "deps", "upstream_bin", "build"]:
    p.add_argument(name, type=Path)
args = p.parse_args()
root = Path(__file__).resolve().parents[1]
obs = root / "libobs"
caption = root / "deps/libcaption"
out = args.build.resolve()
out.mkdir(parents=True, exist_ok=True)
sdk, deps = args.sdk.resolve(), args.deps.resolve()

def generate(name, values):
    template = (obs / (name + ".in")).read_text()
    for key, value in values.items():
        template = template.replace("@" + key + "@", value)
    (out / name).write_text(template)

generate("obsversion.c", {"OBS_VERSION": "33.0.3-Tiny", "OBS_VERSION_CANONICAL": "33.0.3", "OBS_COMMIT": "f2aa9ce"})
generate("obs-core-modules.c", {"OBS_CORE_MODULE_COUNT": str(len(CLASSIC)), "OBS_CORE_MODULE_LIST": ",\n".join(f'"{name}"' for name in sorted(CLASSIC))})
(out / "obsconfig.h").write_text('#pragma once\n#define OBS_DATA_PATH "data"\n#define OBS_PLUGIN_PATH "obs-plugins/64bit"\n#define OBS_RELEASE_CANDIDATE 0\n#define OBS_BETA 0\n')
sources = []
for manifest, folder in [(obs / "CMakeLists.txt", obs), (obs / "cmake/os-windows.cmake", obs), (caption / "CMakeLists.txt", caption)]:
    for block in re.findall(r'target_sources\(\s*(?:libobs|caption)\s+(.*?)\n\)', manifest.read_text(), re.S):
        sources.extend(folder / s for s in re.findall(r'^\s*([\w./-]+\.c)\s*$', block, re.M))
sources += [caption / "src/vtt.c", root / "tiny/div128.c", obs / "obs-hevc.c", obs / "obs-core-modules-loader-win.c", obs / "util/windows/obfuscate.c", out / "obsversion.c", out / "obs-core-modules.c"]
builtin = Path(subprocess.check_output(["clang-19", "-print-resource-dir"], text=True).strip()) / "include"
includes = [builtin, out, obs, caption, caption / "caption", root / "deps/w32-pthreads", deps / "include", sdk / "crt/include"]
includes += [sdk / "sdk/include" / d for d in ["ucrt", "shared", "um", "winrt"]]
def compile_source(source):
    obj = out / (str(source.relative_to(root) if source.is_relative_to(root) else source.name).replace("/", "_") + ".obj")
    cmd = ["clang-19", "-include", str(root / "tiny/div128.h"), "--target=x86_64-pc-windows-msvc", "-fms-extensions", "-fms-compatibility-version=19.44", "-nostdinc", "-std=gnu17", "-O2", "-fms-runtime-lib=dll", "-DIS_LIBOBS", "-DENABLE_HEVC", "-D_WIN32_WINNT=0x0A00", "-DUNICODE", "-D_UNICODE", "-D_CRT_SECURE_NO_WARNINGS", "-Wno-deprecated-declarations", "-Wno-pragma-pack"]
    if source.name == "obs-win-crash-handler.c":
        cmd += ['-DOBS_VERSION="33.0.3-Tiny"']
    subprocess.run(cmd + ["-I"+str(i) for i in includes] + ["-c", str(source), "-o", str(obj)], check=True)
    return obj

with ThreadPoolExecutor(max_workers=4) as pool:
    objects = list(pool.map(compile_source, dict.fromkeys(sources)))
# Use the actual upstream pthread DLL's named exports to make its import library.
dll = args.upstream_bin / "w32-pthreads.dll"
dump = subprocess.check_output(["x86_64-w64-mingw32-objdump", "-p", dll], text=True)
export_block = dump.split("[Ordinal/Name Pointer] Table")[-1].split("The Function Table")[0]
names = re.findall(r'^\s*\[\s*\d+\]\s+(?:\+base\[.*?\]\s+\w+\s+)?([\w]+)\s*$', export_block, re.M)
definition = out / "pthreads.def"
definition.write_text("LIBRARY w32-pthreads.dll\nEXPORTS\n" + "\n".join(names))
subprocess.run(["x86_64-w64-mingw32-dlltool","-d",definition,"-l",out/"pthread.lib"],check=True)
libs = [deps / "lib", sdk/"crt/lib/x86_64", sdk/"sdk/lib/um/x86_64", sdk/"sdk/lib/ucrt/x86_64"]
subprocess.run(["lld-link-19", "/dll", "/errorlimit:0", "/out:"+str(out/"obs.dll"), *["/libpath:"+str(d) for d in libs], *objects, out/"pthread.lib", *[n+".lib" for n in "avcodec avformat avutil swscale swresample jansson zlibstatic avrt dwmapi dxgi winmm rpcrt4 kernel32 user32 gdi32 advapi32 ole32 oleaut32 uuid shell32 psapi".split()]],check=True)
