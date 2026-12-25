# AIP 独立安装版

本地开发构建，适用于 Apple Silicon Mac。解压后双击 install.command，也可在解压目录运行 `sh install.command`。安装仅写入当前用户的 ~/.local，无需管理员权限。若终端找不到 aip，可直接使用 ~/.local/bin/aip。便携使用可直接运行解压目录的 bin/aip，须保留整个目录。

已包含 Python、Pillow、NumPy、SciPy、Cairo、fontTools、FFmpeg 与 ffprobe，可跳过素材手册中的依赖安装。运行 `aip workshop capabilities --json` 检查制作工具。按[数字人手册](studio.md)创建人物和配置服务。外部模型、供应商适配器及凭据需另行配置。包内不带工作区。

重复安装保留上次目录。用 `readlink ~/.local/bin/aip` 确认当前版本位置。卸载时移除该软链接和 ~/.local/share/aip 下对应的 install.* 目录，保留工作区。此版本仅本机测试，未做 Apple 公证。
