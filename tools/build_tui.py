#!/usr/bin/env python3
"""Office Reader build and cache maintenance TUI."""

from __future__ import annotations

import curses
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

ROOT = Path(__file__).resolve().parents[1]


@dataclass(frozen=True)
class Action:
    key: str
    label: str
    description: str
    run: Callable[[], int]


def npm_binary() -> str:
    return "npm.cmd" if os.name == "nt" else "npm"


def run_command(command: list[str]) -> int:
    print("\n$ " + " ".join(command))
    try:
        completed = subprocess.run(command, cwd=ROOT, check=False)
    except FileNotFoundError:
        print(f"找不到命令：{command[0]}")
        return 127
    return completed.returncode


def clean_build_cache() -> int:
    """Remove generated files that can be recreated by a build."""
    paths = (
        ROOT / "dist",
        ROOT / ".vite",
        ROOT / ".cache-tools",
        ROOT / "tools" / "__pycache__",
        # Cargo's workspace target directory is where Tauri keeps package
        # intermediates. Rebuild from a clean directory so only the latest
        # package cache remains on disk.
        ROOT / "target",
        ROOT / "src-tauri" / "target",
        ROOT / "src-tauri" / "src-tauri",
        ROOT / "src-tauri" / "gen" / "schemas",
        ROOT / "packaging" / "updates",
        ROOT / "packaging" / "updates-backups",
    )
    removed = 0
    for path in paths:
        if not path.exists() and not path.is_symlink():
            continue
        if path.is_symlink() or path.is_file():
            path.unlink()
        else:
            shutil.rmtree(path)
        removed += 1
        print(f"已清理：{path.relative_to(ROOT)}")
    if not removed:
        print("没有需要清理的构建缓存。")
    else:
        print(f"已清理 {removed} 个可重建目录。")
    return 0


def frontend_build() -> int:
    return run_command([npm_binary(), "run", "build"])


def desktop_package() -> int:
    """Build the Linux AppImage bundle only."""
    return run_command([
        npm_binary(),
        "run",
        "tauri",
        "build",
        "--",
        "--bundles",
        "appimage",
    ])


def desktop_package_exe() -> int:
    """Build a portable one-file Windows executable on Windows or Linux."""
    if os.name == "nt":
        status = run_command([
            npm_binary(),
            "run",
            "tauri",
            "build",
            "--",
            "--no-bundle",
            "--ci",
        ])
        target_dir = ROOT / "target" / "release"
    else:
        target = "x86_64-pc-windows-gnu"
        try:
            installed_targets = subprocess.run(
                ["rustup", "target", "list", "--installed"],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        except FileNotFoundError:
            print("Linux 交叉编译需要 rustup。")
            return 127
        if target not in installed_targets.stdout.split():
            print(f"缺少 Rust 目标：{target}。请先运行：rustup target add {target}")
            return 1
        if shutil.which("x86_64-w64-mingw32-gcc") is None:
            print("缺少 MinGW 工具链：x86_64-w64-mingw32-gcc。")
            print("Ubuntu/Debian 可安装：sudo apt install gcc-mingw-w64-x86-64")
            return 1

        status = run_command([
            npm_binary(),
            "run",
            "tauri",
            "build",
            "--",
            "--target",
            target,
            "--no-bundle",
            "--ci",
        ])
        target_dir = ROOT / "target" / target / "release"
    if status == 0:
        executable = target_dir / "office-read.exe"
        loader = target_dir / "WebView2Loader.dll"
        portable = target_dir / "OfficeReader.exe"
        if not executable.exists() or not loader.exists():
            print(f"构建命令成功，但缺少 Windows 文件：{executable} 或 {loader}")
            return 1
        if not create_windows_portable(executable, loader, portable):
            return 1
        executable.unlink()
        loader.unlink()
        legacy_installer = target_dir / "OfficeReader-Setup.exe"
        if legacy_installer.exists():
            legacy_installer.unlink()
        print(f"Windows 单文件便携版已生成：{portable.relative_to(ROOT)}")
    return status


def publish_online_update() -> int:
    status = desktop_package_exe()
    if status:
        return status
    if os.name == "nt":
        portable = ROOT / "target" / "release" / "OfficeReader.exe"
    else:
        portable = ROOT / "target" / "x86_64-pc-windows-gnu" / "release" / "OfficeReader.exe"
    return run_command([sys.executable, str(ROOT / "tools" / "publish_update.py"), str(portable)])


def create_windows_portable(executable: Path, loader: Path, portable: Path) -> bool:
    """Embed the app and WebView2 loader into a one-file portable launcher."""
    compiler = shutil.which("x86_64-w64-mingw32-gcc")
    objcopy = shutil.which("x86_64-w64-mingw32-objcopy")
    if not compiler or not objcopy:
        print("缺少 MinGW 编译器，无法生成单文件 Windows 便携版。")
        print("需要：x86_64-w64-mingw32-gcc 和 x86_64-w64-mingw32-objcopy")
        return False

    build_dir = portable.parent / ".installer-build"
    build_dir.mkdir(parents=True, exist_ok=True)
    if portable.exists():
        portable.unlink()
    staged_executable = build_dir / "office-read.exe"
    staged_loader = build_dir / "WebView2Loader.dll"
    shutil.copy2(executable, staged_executable)
    shutil.copy2(loader, staged_loader)
    executable_object = build_dir / "office-read.exe.o"
    loader_object = build_dir / "WebView2Loader.dll.o"
    for source, output in ((staged_executable, executable_object), (staged_loader, loader_object)):
        completed = subprocess.run(
            [objcopy, "-I", "binary", "-O", "pe-x86-64", "-B", "i386:x86-64", source.name, output.name],
            cwd=build_dir,
            check=False,
        )
        if completed.returncode != 0:
            print(f"无法嵌入便携版文件：{source.name}")
            return False

    completed = subprocess.run(
        [
            compiler,
            "-O2",
            "-s",
            "-mwindows",
            "-municode",
            str(ROOT / "tools" / "windows_installer.c"),
            executable_object.name,
            loader_object.name,
            "-o",
            str(portable),
        ],
        cwd=build_dir,
        check=False,
    )
    if completed.returncode != 0 or not portable.exists():
        print("无法生成 Windows 单文件便携版。")
        shutil.rmtree(build_dir, ignore_errors=True)
        return False
    shutil.rmtree(build_dir, ignore_errors=True)
    return True


def desktop_package_deb() -> int:
    """Build the Linux deb bundle only."""
    return run_command([
        npm_binary(),
        "run",
        "tauri",
        "build",
        "--",
        "--bundles",
        "deb",
    ])


def clean_and_package() -> int:
    status = clean_build_cache()
    return status if status else desktop_package()


def line_check() -> int:
    return run_command([npm_binary(), "run", "check:lines"])


def actions() -> list[Action]:
    return [
        Action("1", "清理构建缓存", "删除 dist、Vite 缓存和 Tauri target，不影响源码、依赖和配置。", clean_build_cache),
        Action("2", "构建前端", "执行 vue-tsc 和 Vite 构建。", frontend_build),
        Action("3", "打包 AppImage", "只生成 Linux AppImage，不生成其他 Linux 格式。", desktop_package),
        Action("4", "打包 Windows EXE", "生成双击即可运行的单文件便携版，不需要安装或单独携带 DLL。", desktop_package_exe),
        Action("5", "清理后打包 AppImage", "先移除所有可重建缓存，再只生成 AppImage。", clean_and_package),
        Action("6", "检查文件行数", "运行项目现有的页面和模块行数检查。", line_check),
        Action("7", "打包 Linux deb", "生成 Debian/Ubuntu 安装包（.deb）。", desktop_package_deb),
        Action("8", "发布在线更新", "构建单文件 Windows EXE，并更新本机 Tunnel 发布目录。", publish_online_update),
    ]


def plain_menu() -> int:
    options = actions()
    while True:
        print("\nOffice Reader 构建工具")
        print("=" * 28)
        for action in options:
            print(f"{action.key}. {action.label}：{action.description}")
        print("q. 退出")
        choice = input("\n选择操作：").strip().lower()
        if choice == "q":
            return 0
        selected = next((action for action in options if action.key == choice), None)
        if selected is None:
            print("无效选择。")
            continue
        status = selected.run()
        print(f"\n{selected.label}{'完成' if status == 0 else '失败'}。")
        input("按 Enter 返回菜单…")


def curses_menu(screen: curses.window) -> int:
    curses.curs_set(0)
    screen.keypad(True)
    options = actions()
    selected = 0
    while True:
        screen.erase()
        _, width = screen.getmaxyx()
        screen.addnstr(1, 2, "Office Reader 构建工具", width - 4, curses.A_BOLD)
        screen.addnstr(2, 2, "清理缓存、构建前端和打包桌面应用", width - 4, curses.A_DIM)
        for index, action in enumerate(options):
            attr = curses.A_REVERSE if index == selected else curses.A_NORMAL
            screen.addnstr(5 + index * 2, 4, f"{action.key}. {action.label}", width - 8, attr)
            screen.addnstr(6 + index * 2, 8, action.description, width - 12, curses.A_DIM)
        screen.addnstr(6 + len(options) * 2, 4, "↑/↓ 选择  Enter 执行  q 退出", width - 8, curses.A_DIM)
        screen.refresh()
        key = screen.getch()
        if key in (ord("q"), ord("Q"), 27):
            return 0
        if key in (curses.KEY_UP, ord("k")):
            selected = (selected - 1) % len(options)
        elif key in (curses.KEY_DOWN, ord("j")):
            selected = (selected + 1) % len(options)
        elif key in (curses.KEY_ENTER, 10, 13):
            curses.endwin()
            status = options[selected].run()
            input("\n按 Enter 返回菜单…")
            screen = curses.initscr()
            curses.curs_set(0)
            screen.keypad(True)
            if status:
                return status


def main(argv: list[str]) -> int:
    commands = {
        "clean": clean_build_cache,
        "frontend": frontend_build,
        "package": desktop_package,
        "exe": desktop_package_exe,
        "package-exe": desktop_package_exe,
        "publish-update": publish_online_update,
        "deb": desktop_package_deb,
        "package-deb": desktop_package_deb,
        "clean-package": clean_and_package,
        "check": line_check,
    }
    if len(argv) > 1:
        command = argv[1]
        if command in {"-h", "--help"}:
            print("用法：python3 tools/build_tui.py [clean|frontend|package|deb|exe|package-exe|publish-update|package-deb|clean-package|check]")
            return 0
        action = commands.get(command)
        if action is None:
            print(f"未知命令：{command}", file=sys.stderr)
            return 2
        return action()
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        print("非交互终端，请指定命令：clean、frontend、package、deb、exe、package-exe、publish-update、package-deb、clean-package 或 check。")
        return 2
    try:
        return curses.wrapper(curses_menu)
    except curses.error:
        return plain_menu()


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
