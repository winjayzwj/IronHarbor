# Windows 中文字体

客户端内置 Iron Harbor Sans 的常规体和粗体，无需把字体安装到系统。它们是 [Noto Sans SC](https://github.com/google/fonts/tree/main/ofl/notosanssc) 的静态子集，保留原始版权及 [SIL Open Font License 1.1](OFL.txt)，仅字体受该许可约束。窗口里的少数图标使用 Windows 系统字体。

新界面加入生僻字时，在仓库根目录重新生成并核对两个字体文件。日常构建直接读取仓库中的字体，无需安装 Python。

```sh
python -m pip install fonttools==4.60.2
python scripts/subset-font.py 'path/to/NotoSansSC[wght].ttf'
```

原始字体的 Git blob 为 `fb0637bafbcd804fe32152370a1225990745b4bc`，生成脚本会核对完整文件的 SHA-256，然后从 Rust 源码收集字符。
