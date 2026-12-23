# Editing Theia in OpenPencil

Open [Theia.fig](Theia.fig) in OpenPencil. It contains three 1040 × 720 frames with editable text, controls, icons, and sample feedback. In **02 Recording**, hide the **Sample display** layer to see the floating toolbar on a transparent background. The sample workspace is fictional.

The file embeds the TL mark and the Sight watercolor. The title uses Cormorant Garamond Medium, controls use IBM Plex Sans, and keyboard hints use IBM Plex Mono. If OpenPencil reports missing fonts, use the [bundled fonts](../desktop/identity/fonts/). In **01 Ready**, expand **Hero** to change the artwork crop.

## Change the app

Select the **Theia** variable collection in OpenPencil and edit a value. For example, changing `accent` updates the primary action and selection color. To change a button, edit the content of its named text layer. Try changing the text of `label:start` from "Start recording" to "Record now". Keep the layer name intact. The other editable labels are `label:new`, `label:export`, `label:notes`, `label:images`, and `label:feedback`.

Save the document as `design/Theia.fig`. From the project root, run these commands with Node 24 after `npm ci`.

```sh
npm run design:sync
npm run design:check
cargo run
```

The sync command reads the saved file using the project's OpenPencil CLI and writes [the Rune theme](../src/theme.rs). Commit the generated file with the design. Rebuild to update the packaged app.

| Variables | What to edit |
| --- | --- |
| `bg`, `panel`, `line` | Window background, panels, and dividers |
| `ink`, `muted` | Primary and secondary text |
| `accent`, `soft`, `danger` | Actions, selected states, and recording indicators |
| `gold` | Decorative seams. Keep text on the higher-contrast ink colors. |
| `radius`, `sidebar-width` | Corner radius and point list width |
| `toolbar-gap`, `control-height`, `body-size` | Control spacing, height, and text size |

Use one mode with opaque colors and pixel sizes. Keep variable names unchanged. The exporter validates the values before writing Rust constants.

## Change the layout

The frames describe the screen structure. To add or move a control, update the frame and implement the same change in [the Rune views](../src/ui.rs). Only shared variables and the six named button labels sync automatically. To preview the frames without opening the editor, run this command from the project root.

```sh
npx --no-install openpencil export design/Theia.fig -f png -o theia-preview.png
```
