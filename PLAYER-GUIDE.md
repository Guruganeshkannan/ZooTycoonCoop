# Zoo Tycoon Co-op v0.2

## Install on both PCs

1. Save your zoo and close Zoo Tycoon.
2. Run **ZooTycoonCoop-v0.2-Setup.exe**.
3. Select the Zoo Tycoon Complete Collection folder containing `zoo.exe`. Setup generates the menus from the installed game and backs up any existing mod files.
4. Start Zoo Tycoon normally.

Each player needs a matching copy of Zoo Tycoon Complete Collection for Windows. If your installation asks for the disc, use your original game media.

## Play on the same network

1. Host selects **Create Session**, chooses **New Zoo** or **Load Saved Zoo**, and clicks **Host** in LAN mode.
2. Host shares the IP address and eight-digit room code shown in the session panel.
3. Guest selects **Join Session** in LAN mode, enters the IP address and room code, and clicks **Join**. The host's zoo loads on the guest's PC.
4. Open **Chat** in the HUD to send a message. After your friend builds, **Go to Build** centers the camera on their latest edit.

If Windows asks for network permission, allow Zoo Tycoon on the private network you use with your friend. LAN and relay use TCP port 28743. If the guest loses the connection, try joining again with the same room details once the host shows **Waiting for rejoin**.

## Relay

Choose **Relay** in the Create or Join panel. The host can click **Start Relay Here** to launch the bundled relay. Both players must be able to reach the relay address, such as over a private VPN. A local relay does not automatically make the game reachable across the internet.

## Restore the previous installation

Close the game. Setup stores replaced files in a timestamped `CoopBackup-*` folder inside the game directory. Copy those files back to the same relative locations. For any of the following paths that lacked a previous file, remove the file setup added.

- `res-openzt.dll`
- `langcoop.dll`
- `dlupdate/coopmenu.ztd`
- `ZooRelay.exe`

## Release status

v0.2 is experimental. The original game was tested with a local guest for save transfer, chat, remote path placement, and camera movement. Simultaneous construction on two physical PCs and full simulation parity still need verification. Keep a separate copy of important saves.

The setup includes a modified build of [OpenZT v0.1.2](https://github.com/openzt1/openzt/tree/v0.1.2), upstream license MIT OR Apache-2.0. The mod's source is available in this repository. Setup uses the player's installed game resources to generate the menu.

## Changes since v0.1

The current source processes incoming updates at 25 ms intervals when the game loop allows. Guest edits that cross a map refresh can be reapplied to the new map. The latest remote placement also uses the in-game object highlight when no mouse highlight is active. The highlight still needs a live visual test.

Local smoke tests on a 233 × 233 map accepted 144 path placements and retained them after refresh and reconnect. Wi-Fi latency and two-PC performance can differ. During a live session, some fence sections arrived before a conflict and disconnect. Changes made while disconnected do not replay. Wait until both games show Connected before continuing. If one fence section consistently fails while connected, include its type and the tile in a bug report.

### Optional sandbox budget

On the host, create an empty file named `Coop-Unlimited-233x233.txt` beside `zoo.exe` and restart the game. On 233 × 233 maps, cash below $1 million refills to $10 million. Remove the file and restart to disable future refills. Existing save balances are preserved.

## Fence corrections in v0.2

Install v0.2 on both PCs. The host can send the guest a correction for a rejected fence edge. If that correction cannot be applied safely, the guest requests a map refresh. Simulated correction tests passed. The in-game behavior still needs verification on two PCs.
