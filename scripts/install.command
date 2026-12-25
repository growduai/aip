#!/bin/sh
set -eu
src=$(cd "$(dirname "$0")" && pwd -P)
prefix="$HOME/.local"
link="$prefix/bin/aip"
mkdir -p "$prefix/bin" "$prefix/share/aip"
if [ -e "$link" ] || [ -L "$link" ]; then
    case "$(readlink "$link" || true)" in
        "$prefix/share/aip"/install.*/bin/aip) ;;
        *) echo "已有其他安装，请先检查 $link"; exit 1 ;;
    esac
fi
target=$(mktemp -d "$prefix/share/aip/install.XXXXXXXX")
for part in bin lib licenses studio.md portrait.md workshop.md standalone.md; do
    cp -R "$src/$part" "$target/"
done
env -i HOME="$HOME" PATH=/usr/bin:/bin "$target/bin/aip" workshop capabilities --json >/dev/null
env -i HOME="$HOME" PATH=/usr/bin:/bin PYTHONHOME="$target" PYTHONNOUSERSITE=1 "$target/bin/python3" -B -c 'import PIL.Image, scipy.ndimage, numpy, cairo, fontTools'
"$target/bin/ffmpeg" -version >/dev/null
"$target/bin/ffprobe" -version >/dev/null
ln -s "$target/bin/aip" "$target/next"
mv -f "$target/next" "$link"
echo "安装成功 $link"
"$link" --version
