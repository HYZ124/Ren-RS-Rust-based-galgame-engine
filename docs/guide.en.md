# RenRS guide for Windows

[Home](../README.md) · [中文教程](../README_HOW_TO_USE.md)

RenRS turns plain-text scripts, character art, and backgrounds into a visual novel. This guide uses the included game, *An After-School Promise*. The editor uses Chinese labels. You can write your dialogue and choices in English.

## 1. Play a game

If you have a game ZIP, extract it to a folder you can write to. Open `放学后的约定.exe` and keep `game.pak` and `assets/` next to it. You can skip the build steps.

| Action | Key or button |
| --- | --- |
| Start the story | Click **开始** or press Enter on the title screen. To resume, start first, then open the menu and load your save. |
| Show the full line, then advance | Click, Space, or Enter. Click a choice or press 1–9 to select it in order. |
| Read earlier dialogue | B or **回顾** |
| Go back | Backspace or **回退** restores the previous line or choice, including the scene and values. The last 100 steps stay in memory until a restart, script reload or save load. |
| Recorded dialogue | T toggles the creator’s voice clips. Auto-advance waits for playback. Unvoiced lines stay silent. |
| Play music | M or **歌单**. Click a song to play it. |
| Advance automatically | **自动**. Playback waits at choices. Click **暂停** to stop auto-advance. |
| Save or load | Esc or **菜单**, then **存档** (save) or **读档** (load). |

Save before quitting. The player stores one slot in `assets/save1.txt`. If it is missing, the game checks for an older `save1.txt` or `save.txt` beside the executable. To add a song, open **歌单**, click **打开音乐文件夹** (Open music folder), copy in an MP3, and click **刷新歌单** (Refresh).

### Optional voice acting

Place recordings in `assets/voice/`. Add `voice hello.mp3` on its own line immediately before the dialogue or narration it belongs to. Repeat for each voiced line. Only referenced clips are exported to `game.pak`.

### Optional voice acting

Place recordings in `assets/voice/`. Add `voice hello.mp3` on its own line immediately before the dialogue or narration it belongs to. Repeat for each voiced line. Only referenced clips are exported to `game.pak`.

## 2. Open the editor

If you have the source repository, install stable Rust and the matching Windows build tools. For MSVC, select **Desktop development with C++** in Visual Studio Build Tools. Open PowerShell in the folder containing `Cargo.toml` and run the following command. The first build downloads dependencies.

```powershell
.\build.bat
```

Keep both executables together. Open `creator.exe` to edit. The editor uses `rust-galgame-engine.exe` for the player build. You only need to rebuild after changing the engine code.

1. Open **剧本** (Script). Replace the first line that starts with `Yuki:` with `Yuki: Look at that sunset!`. Keep the indentation.
2. Click **重载并预览** (Reload and preview). Press F1 to hide the editor and advance to Yuki’s first line.
3. Press F1 again and click **保存剧本** (Save script). Run `开始运行.bat` to play the saved sample without the editor.

Preview includes unsaved script edits. Playtesting reads saved files. Export creates an independent copy, so export again after making changes.

## 3. Try a branching story

### Set up the title screen

Open **主页** in the editor. Enter a title, choose a background from `assets/bg/`, and click **保存主页**. Leave the title blank if the artwork already includes it. Click **开始** to preview and press F1 to return.

The only default button is **开始** (Start). For an optional bonus scene, add `label bonus:` after the main story's `end`, write the scene, then save and reload the script. In **主页**, click **添加按钮**, enter a caption, select `bonus`, and save. This opens a fresh scene at that label. The editor saves these settings in `home.ini` and includes them in `game.pak`.

### Write a choice

The sample's `values.ini` stays active during preview. You may see warnings about missing labels. If you keep the new story, update or remove obsolete rules in **数值** before exporting.

Save your current work first. In the sample project, replace the contents of **剧本** with this script and click **重载并预览**. To discard the experiment, exit and reopen `creator.exe` without saving.

```text
label start:
    bg sunset
    char yuki normal left
    The last bell rings.
    Yuki: Want to walk through the park?
    menu:
        "Let's go!":
            jump park
        "Maybe tomorrow":
            jump goodbye

label park:
    bg park
    face yuki happy
    Yuki: I know a shortcut!
    jump goodbye

label goodbye:
    Yuki: See you tomorrow!
    end
```

Keep the indentation under `menu:`. A `label` names a scene, `jump` goes to it, and `end` finishes the story. The first choice visits the park before saying goodbye. The second goes straight to goodbye.

The sample [main script](../story.txt) uses `include routes/weekend.txt` to load [separate routes](../routes/weekend.txt). The library and park routes both use `call bookmark` to play a shared scene. A `return` resumes the calling route on the next line. Edit route files in a UTF-8 text editor, save them, then click **重载并预览**. Use **跳到故事线** (Jump to route) to preview a specific label.

## 4. Find the right file

For a startled jump, put `shake yuki panic` on its own line before dialogue. Use `shake yuki shy` for a gentle tremble. Both settle automatically. Use `shake yuki off` to stop early. The **角色** tab lets you preview and copy either command with **惊恐** or **脸红**. Pair the motion with `yuki[shy]: Hello…` and a blushing portrait for the facial expression. See the [playable example](../examples/shake.txt).

Open **角色** (Characters) to preview PNGs. Choose a character and expression, then hover over the portrait to test the reaction. Select a position and optionally **镜像** (Mirror). Click **复制上场** (Copy entrance), **复制走位** (Copy movement), or **复制台词** (Copy dialogue starter), then paste into **剧本**. Add your own text after the dialogue starter.

```text
role yuki Snow #e3caff
char yuki normal left
yuki: Over here!
move yuki center
yuki[happy]: Found you!
end
```

Define a display name and optional color once with `role`. Keep using the ID in commands and filenames. Here, Snow walks to the center and smiles. Use `mirror yuki on` to flip the portrait or `touch yuki off` to disable hover reactions. Use `off` and `on` respectively to reverse these settings. Both reset on leaving the scene with `hide`. See the [character example](../examples/characters.txt).

| Folder or file | How to use it |
| --- | --- |
| [assets/bg/](../assets/bg/) | Put images directly in this folder. `bg park` loads `park.png`. In **背景** (Background), click **刷新图片** (Refresh), choose an image, then **保存到当前场景** (Save to current scene). |
| [assets/chars/](../assets/chars/) | `char yuki normal left` shows `yuki_normal.png`. `face yuki happy` switches to `yuki_happy.png`. `hide yuki` removes her. |
| Hover expressions | Put `yuki_touch.png` in the same character folder. Match the original transparent canvas and pose. Use `yuki_happy_touch.png` for a smile-specific reaction. Moving away restores the current expression. |
| [assets/music/](../assets/music/) | Songs are sorted by filename. Prefix names with 01, 02, and so on to set the order. |
| [theme.toml](../theme.toml) | Open **样式** (Style), choose a [preset](../themes/), adjust text size and colors, then click **保存样式** (Save style). |

### Custom stats and speech bubbles

Open the **数值** tab to edit `values.ini` beside `story.txt`. Try this with the bundled weekend story. Save with **保存数值并预览** to restart the preview.

```ini
[yuki]
Trust = 0
Mood = 20, -50, 50
at library Trust +5
at park Mood -3
气泡 = Hmm… | Nice breeze!
气泡.shy = Oh…
气泡.touch = Hey!
```

Press **V** to view stats and **B** to review changes. Choose the library to gain 5 Trust. Each visit to a label runs its rules in file order. A single integer starts a stat on a 0–100 scale. Three integers set the initial value, minimum and maximum. Use `+5`, `-3` or `=10` to add, subtract or set a value.

To unlock an ending, create labels named `check` and `together` in the story and add `at check if Trust >= 5 -> together` under `[yuki]`. A successful jump skips later rules at that label. See the [complete story](../examples/full_example.txt) and [matching rules](../examples/full_example.values.ini).

Keep the Chinese keyword `气泡` for random phrases. Separate phrases of up to 16 characters with `|`. Add an expression suffix for a specific face or `.touch` for hover. The export includes these settings in `game.pak`. Players can view stats, and saved games remember them.

## 5. Start your own project

Run these commands from the repository root to keep the sample intact. The first creates a project from the [starter script](../templates/story.txt). Use just the second line to reopen it.

```powershell
.\creator.exe --new MyGame | Out-String
.\creator.exe MyGame/story.txt
```

Use `MyGame/assets/` for your own images and music. Run `.\rust-galgame-engine.exe MyGame/story.txt` to playtest this project. The root batch launcher opens the original sample.

## 6. Check and export

1. Save your changes. Run `.\creator.exe --check MyGame/story.txt | Out-String` from the repository root. For the sample, use `story.txt` instead. Check the reported files and line numbers, then play each route from the beginning.
2. Review all images and MP3s in the asset folders. Export includes supported files even if the story never uses them. Only ship files you have permission to distribute.
3. Open your project in the editor and click **导出玩家版** (Export game). Zip the entire new folder, such as `玩家版-1`. Extract a second copy to test saving, loading, and music. Share the original ZIP so it stays free of test saves.

The player has no editing tools. The unencrypted `game.pak` holds the combined script, stats, theme, and images. MP3s stay in `assets/music/` so players can change the playlist.

## How the engine works

[script.rs](../src/script.rs) reads the script and resolves labels. [main.rs](../src/main.rs) runs each step until it reaches dialogue, a choice, or the end. It draws the scene using the current background, characters, and [theme](../src/theme.rs). [controls.rs](../src/controls.rs) handles menus and [music.rs](../src/music.rs) handles playback.

The creator build adds the [editor](../src/studio.rs) and [background picker](../src/background.rs). [package.rs](../src/package.rs) exports the game and reads its resources during playback.
