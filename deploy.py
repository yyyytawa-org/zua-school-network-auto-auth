#!/usr/bin/env python3
"""校园网自动认证 —— 交互式部署（只负责推送和启停，不构建）"""

import getpass
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

DEFAULT_REMOTE_DIR = "/data/local/tmp"
SCRIPT_NAME = "campus_auth.sh"
BIN_NAME = "zua-school-network-auto-auth"


def run(cmd, check=True):
    print(f"$ {' '.join(cmd)}")
    r = subprocess.run(cmd)
    if check and r.returncode != 0:
        raise RuntimeError(f"命令失败 (exit={r.returncode}): {' '.join(cmd)}")
    return r.returncode


def ask(prompt, default=None):
    suffix = f" [{default}]" if default else ""
    while True:
        v = input(f"{prompt}{suffix}: ").strip()
        if v:
            return v
        if default:
            return default
        print("不能为空")


def ask_path(prompt, must_exist=True):
    while True:
        v = ask(prompt)
        p = Path(v).expanduser().resolve()
        if must_exist and not p.exists():
            print(f"路径不存在: {p}")
            continue
        return p


def ask_password(prompt):
    while True:
        v = getpass.getpass(prompt)
        if v:
            return v
        print("不能为空")


def ask_yes(prompt, default=False):
    hint = "Y/n" if default else "y/N"
    v = input(f"{prompt} ({hint}): ").strip().lower()
    if not v:
        return default
    return v.startswith("y")


def find_adb():
    """优先用 PATH 里的 adb，找不到返回 None"""
    p = shutil.which("adb")
    return Path(p) if p else None


def write_device_script(ssid, user, password, auth_host, debug, remote_bin):
    content = f"""#!/system/bin/sh
set -e
BIN={remote_bin}
LOG=/data/local/tmp/campus_auth.log
PIDFILE=/data/local/tmp/campus_auth.pid

export TARGET_SSID='{ssid}'
export CAMPUS_USER='{user}'
export CAMPUS_PASS='{password}'
export CAMPUS_AUTH_HOST='{auth_host}'
export DEBUG='{debug}'

start() {{
    if [ -f "$PIDFILE" ]; then
        OLD=$(cat "$PIDFILE")
        if kill -0 "$OLD" 2>/dev/null; then
            echo "已在运行 (pid=$OLD)，先停止"
            kill "$OLD" 2>/dev/null || true
            sleep 1
        fi
        rm -f "$PIDFILE"
    fi
    [ -x "$BIN" ] || {{ echo "二进制不存在或不可执行: $BIN"; exit 1; }}
    nohup "$BIN" > "$LOG" 2>&1 &
    echo $! > "$PIDFILE"
    echo "已启动 (pid=$(cat $PIDFILE))，日志: $LOG"
}}

stop() {{
    [ -f "$PIDFILE" ] && kill "$(cat $PIDFILE)" 2>/dev/null || true
    rm -f "$PIDFILE"
    echo "已停止"
}}

status() {{
    if [ -f "$PIDFILE" ] && kill -0 "$(cat $PIDFILE)" 2>/dev/null; then
        echo "running pid=$(cat $PIDFILE)"
    else
        echo "stopped"
    fi
}}

case "${{1:-start}}" in
    start)  start ;;
    stop)   stop ;;
    status) status ;;
    log)    tail -f "$LOG" ;;
    *)      echo "用法: $0 {{start|stop|status|log}}"; exit 1 ;;
esac
"""
    fd, path = tempfile.mkstemp(suffix=".sh", text=True)
    with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
        f.write(content)
    return path


def do_push(adb, bin_path, remote_dir, ssid, user, password, auth_host, debug):
    remote_bin = f"{remote_dir}/{BIN_NAME}"
    remote_script = f"{remote_dir}/{SCRIPT_NAME}"

    print(f"\n[1/2] 推送二进制 {bin_path} -> {remote_bin}")
    run([str(adb), "push", str(bin_path), remote_bin])
    run([str(adb), "shell", "chmod", "+x", remote_bin])

    print(f"[2/2] 生成并推送启动脚本 -> {remote_script}")
    tmp = write_device_script(ssid, user, password, auth_host, debug, remote_bin)
    try:
        run([str(adb), "push", tmp, remote_script])
        run([str(adb), "shell", "chmod", "+x", remote_script])
    finally:
        os.unlink(tmp)
    print("✅ 推送完成")


def main():
    print("=== 校园网自动认证部署 ===\n")

    # adb
    adb = find_adb()
    if adb:
        print(f"检测到 adb: {adb}")
        if not ask_yes("使用这个 adb?", default=True):
            adb = ask_path("adb 路径")
    else:
        print("PATH 中未找到 adb")
        adb = ask_path("adb 路径")

    # 二进制
    bin_path = ask_path("本地二进制路径 (交叉编译产物)", must_exist=True)

    # 远程目录
    remote_dir = ask("设备远程目录", default=DEFAULT_REMOTE_DIR)

    # 配置
    print("\n--- 认证配置 ---")
    ssid = ask("校园网 SSID (TARGET_SSID)")
    user = ask("账号 (CAMPUS_USER)")
    password = ask_password("密码 (CAMPUS_PASS，不回显): ")
    auth_host = ask("认证服务器 IP (CAMPUS_AUTH_HOST)", default="202.196.169.166")
    debug = "1" if ask_yes("开启 DEBUG?", default=False) else "0"

    print("\n[摘要]")
    print(f"  adb        : {adb}")
    print(f"  二进制     : {bin_path}")
    print(f"  远程目录   : {remote_dir}")
    print(f"  SSID       : {ssid}")
    print(f"  账号       : {user}")
    print(f"  密码       : ********")
    print(f"  认证IP     : {auth_host}")
    print(f"  DEBUG      : {debug}")

    if not ask_yes("\n确认推送?", default=True):
        print("已取消")
        return

    try:
        do_push(adb, bin_path, remote_dir, ssid, user, password, auth_host, debug)
    except RuntimeError as e:
        print(f"❌ {e}", file=sys.stderr)
        return

    remote_script = f"{remote_dir}/{SCRIPT_NAME}"

    while True:
        print("\n=== 操作菜单 ===")
        print("  1) 启动")
        print("  2) 停止")
        print("  3) 查看状态")
        print("  4) 查看日志 (Ctrl-C 返回)")
        print("  5) 重新推送 (改配置)")
        print("  q) 退出")
        choice = input("选择: ").strip().lower()

        try:
            if choice == "1":
                run([str(adb), "shell", "sh", remote_script, "start"])
            elif choice == "2":
                run([str(adb), "shell", "sh", remote_script, "stop"])
            elif choice == "3":
                run([str(adb), "shell", "sh", remote_script, "status"])
            elif choice == "4":
                try:
                    run([str(adb), "shell", "sh", remote_script, "log"], check=False)
                except KeyboardInterrupt:
                    print("\n(日志已退出，进程仍在后台运行)")
            elif choice == "5":
                os.execv(sys.executable, [sys.executable] + sys.argv)
            elif choice == "q":
                return
            else:
                print("无效选项")
        except KeyboardInterrupt:
            print("\n(已中断)")
        except RuntimeError as e:
            print(f"❌ {e}", file=sys.stderr)


if __name__ == "__main__":
    main()