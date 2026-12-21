"""Windows setup for Zoo Tycoon Co-op."""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import tkinter as tk
from datetime import datetime
from pathlib import Path
from tkinter import filedialog, messagebox

from build_ui import build_layout

FILES = ("res-openzt.dll", "langcoop.dll", "ZooRelay.exe", "dlupdate/coopmenu.ztd")


def install(game, payload):
    if not (game / "zoo.exe").is_file() or not (game / "ZUPDATE1/ui4.ztd").is_file():
        raise ValueError("Select the Zoo Tycoon Complete Collection folder containing zoo.exe.")
    running = subprocess.check_output(
        ["tasklist.exe", "/FI", "IMAGENAME eq zoo.exe", "/FO", "CSV", "/NH"],
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    if b'"zoo.exe"' in running.lower():
        raise ValueError("Save your zoo and close Zoo Tycoon before installing.")

    backup = game / ("CoopBackup-" + datetime.now().strftime("%Y%m%d-%H%M%S-%f"))
    with tempfile.TemporaryDirectory(prefix="ZooCoop-") as folder:
        stage = Path(folder)
        build_layout(game, stage)
        for name in FILES[:-1]:
            shutil.copy2(payload / name, stage / name)
        for name in FILES:
            if (game / name).is_file():
                previous = backup / name
                previous.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(game / name, previous)
        updated = []
        try:
            for name in FILES:
                target = game / name
                target.parent.mkdir(parents=True, exist_ok=True)
                with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as file:
                    temporary = Path(file.name)
                try:
                    shutil.copy2(stage / name, temporary)
                    os.replace(temporary, target)
                    updated.append(name)
                finally:
                    temporary.unlink(missing_ok=True)
        except OSError:
            for name in reversed(updated):
                if (backup / name).is_file():
                    os.replace(backup / name, game / name)
                else:
                    (game / name).unlink()
            raise
    return backup if backup.exists() else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--build-layout", type=Path, nargs=2, metavar=("GAME", "OUTPUT"))
    args = parser.parse_args()
    if args.build_layout:
        build_layout(*args.build_layout)
        return
    root = tk.Tk()
    root.withdraw()
    payload = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parent))
    while True:
        folder = filedialog.askdirectory(title="Zoo Tycoon Co-op v0.2 — Select game folder", parent=root)
        if not folder:
            break
        try:
            backup = install(Path(folder), payload)
        except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
            messagebox.showerror("Zoo Tycoon Co-op setup", str(error), parent=root)
            continue
        detail = f"\n\nPrevious files are backed up in {backup}." if backup else ""
        messagebox.showinfo("Zoo Tycoon Co-op v0.2", "Setup complete. Open Zoo Tycoon and choose Create Session or Join Session." + detail, parent=root)
        break
    root.destroy()


if __name__ == "__main__":
    main()
