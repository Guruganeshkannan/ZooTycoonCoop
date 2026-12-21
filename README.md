# Zoo Tycoon Co-op

An experimental two-player mod for Zoo Tycoon Complete Collection on Windows. Create or join a LAN session in the original game, share a zoo, exchange chat messages, and jump to the other player's latest build location. The optional relay can be started from the session menu.

## Play the v0.2 prerelease

[Download Windows Setup](https://github.com/Guruganeshkannan/ZooTycoonCoop/releases/tag/v0.2) · [Player guide](PLAYER-GUIDE.md) · [Report a bug](https://github.com/Guruganeshkannan/ZooTycoonCoop/issues/new/choose)

1. Close Zoo Tycoon on both PCs and run the same setup on each.
2. Select your existing **Zoo Tycoon Complete Collection** folder.
3. Start the game. On the same network, one player chooses **Create Session** and the other chooses **Join Session**.

The optional relay forwards traffic. The host's game runs the zoo and must stay open. Save transfer, guest path placement, chat, and camera movement passed local tests. Live two-PC play has shown fence sync and connection issues. Back up important saves before testing.

Both players need v0.2. It adds faster build updates, remote build highlighting, and single-edge fence correction. The new fence correction still needs a live two-PC test.

## Build

Use a 32-bit MSVC developer PowerShell with Rust, Git, Python 3.11 or later, and the Windows SDK. Use matching legally obtained installations on both PCs. The layout generator reads resources from your installed game.

```powershell
python -m pip install Pillow pyinstaller
.\Coop\engine\build.ps1 -Destination .\dist
python Coop/engine/build_ui.py 'C:\Games\Zoo Tycoon' dist
rc.exe /nologo /fo dist/menu.res Coop/menu.rc
link.exe /nologo /dll /noentry /machine:x86 /out:dist/langcoop.dll dist/menu.res
python -m PyInstaller --onefile --name ZooRelay --distpath dist Coop/engine/relay.py
python Coop/engine/test_relay.py
```

With the game closed, copy `dist/res-openzt.dll`, `dist/langcoop.dll`, `dist/dlupdate/coopmenu.ztd`, and `dist/ZooRelay.exe` into the matching paths in each game folder. Back up any existing mod files. Launch `zoo.exe` on both PCs. The host uses **Create Session**, chooses a new or saved zoo, and shares the host IP and room code. The guest uses **Join Session**.

The relay is intended for trusted networks. LAN hosting, save transfer, chat, guest path placement, and camera movement have been exercised in the original game with a local test peer. Full two-PC gameplay and complete simulation parity are still being tested.

The mod builds against [OpenZT v0.1.2](https://github.com/openzt1/openzt/tree/v0.1.2). Zoo Tycoon and its assets belong to their respective owners. This repository contains mod source and build scripts. Generated game layouts, game files, saves, and binaries are excluded.

## Package the installer

To build the standalone setup after building the three binaries in dist, run this from the repository root.

```powershell
python -m PyInstaller --onefile --windowed --name ZooTycoonCoop-v0.2-Setup --add-data 'dist/res-openzt.dll;.' --add-data 'dist/langcoop.dll;.' --add-data 'dist/ZooRelay.exe;.' Coop/engine/setup.py
```
