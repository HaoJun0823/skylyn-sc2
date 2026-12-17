"""Alpha 14.9 部署脚本：备份自定义文件后解压覆盖源码。

用法：python tools/deploy_alpha14_9.py

说明：
- zip 顶层是 skylyn-sc2/，本脚本去掉该前缀解压到项目根目录。
- 只覆盖 zip 里存在的文件；vendor/、attach-verify.rs、probe_out/ 等
  自定义内容 zip 里没有，不会被删除。
- 会被覆盖的自定义文件（Cargo.toml、host-probe/Cargo.toml、bat、INFO）
  先备份到 probe_out/alpha14-9-deploy-backup/。
"""
import shutil
import zipfile
from pathlib import Path

ROOT = Path(r"E:/Projects/skylyn-sc2")
ZIP = Path(r"G:/Downloads/skylyn-sc2-alpha14-9-native-reproducibility-gate-preview.zip")
PREFIX = "skylyn-sc2/"
BACKUP = ROOT / "probe_out" / "alpha14-9-deploy-backup"

# 会被 zip 覆盖、且我们自己改过的文件 -> 先备份
CUSTOM_FILES = [
    "Cargo.toml",
    "host-probe/Cargo.toml",
    "快速查看效果.bat",
    "INFO.txt",
]

# 绝对不能被覆盖/删除的自定义资产（存在性校验）
MUST_KEEP = [
    "vendor/rust-sc2/src/client.rs",
    "vendor/sc2-proto/src/lib.rs",
    "host-probe/src/bin/attach-verify.rs",
]


def main():
    if not ZIP.exists():
        raise SystemExit(f"找不到 zip: {ZIP}")

    BACKUP.mkdir(parents=True, exist_ok=True)
    print("== 备份自定义文件 ==")
    for rel in CUSTOM_FILES:
        src = ROOT / rel
        if src.exists():
            dst = BACKUP / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
            print(f"  备份 {rel}")

    print("== 解压覆盖 ==")
    count = 0
    with zipfile.ZipFile(ZIP) as z:
        for info in z.infolist():
            name = info.filename.replace("\\", "/")
            if not name.startswith(PREFIX):
                continue
            rel = name[len(PREFIX):]
            if not rel:
                continue
            target = ROOT / rel
            if info.is_dir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            with z.open(info) as src, open(target, "wb") as dst:
                shutil.copyfileobj(src, dst)
            count += 1
    print(f"  覆盖/新增 {count} 个文件")

    print("== 校验必须保留的资产 ==")
    missing = [r for r in MUST_KEEP if not (ROOT / r).exists()]
    if missing:
        print("  !! 以下资产缺失，需人工处理:", missing)
    else:
        print("  全部保留 OK")

    print("== 完成 ==")


if __name__ == "__main__":
    main()
