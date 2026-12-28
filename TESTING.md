# Testing First-Person 3D Skin Layers on the Muse VM

A ready-made Horizon install lives on this VM at `~/workspace/horizon-test/`:

- Launcher: Horizon launcher 0.2.149 (official release build)
- Game: Nightly `nightly-2026-12-28-a397cae` — the exact build this mod is
  pinned to — installed and selected for the default instance
- This mod's `.hmod` is already in the instance's `horizon-mods/` folder and
  enabled in `horizon-mods.txt` (alongside Hypixel Extras)

## Steps

1. Start the launcher with the isolated test homes (never the real ones):

   ```sh
   ~/workspace/horizon-test/run-launcher.sh
   ```

   (`run-launcher.sh` sets `HORIZON_HOME`, `HORIZON_LAUNCHER_HOME` and the
   XDG folders to scratch dirs inside `~/workspace/horizon-test/`.)

2. Sign in with a Microsoft account that owns Minecraft: Java Edition
   (launcher: Accounts → Sign in). Nobody else can do this step for you.

3. Click **Prepare** if asked: the first launch prepares Minecraft 26.4.1's
   resources from Mojang, which needs that signed-in account.

4. The first time the game starts with native mods enabled, the launcher
   asks you to trust native code — accept it for these mods (they run with
   your rights, like any native mod).

5. In game: enable **Options → Skin Customization → 3D Skin Layers** (the
   built-in third-person option), then **Options → Mods → First-Person 3D
   Skin Layers → Config** to set the slab depth. In first person your
   sleeve should now have the same extruded depth as in third person.

Headless check without playing: `./run-launcher.sh play` starts the client
once an account is signed in.
