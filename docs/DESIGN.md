# Quintray: interface design

Open `design/preview.html` in a browser first. It is the reference for look, motion and wording. It uses sample data and converts nothing. Rebuild it properly in React, do not paste it in.

## The idea

A small red wooden house stands in a quiet valley, open at the front like a doll's house. It has five rooms, and each room is a tool. The room you choose slides out like a tray (which is where the name Quintray comes from) and its lamp lights up. The panel you work in is a warm window beside it.

The valley has two seasons, and the person chooses with two symbols in the header: a snowflake and a sun. It is the same place in both. Only the light, the ground, the air and what grows around the house change. Keep the outside calm and the rooms warm in every new screen. That is what makes the app feel like home.

Someone who covers the menu must still be able to say what each room is for. So every room has one large object that does the job, and that object shows the person's real files and real numbers, never decoration.

| Tool | Room | The object that does the job | Around it |
| --- | --- | --- | --- |
| Convert | Workshop, ground floor left | A machine on a conveyor belt. Files wait on the left with their old type on them (HEIC, MKV) and leave on the right with the new one (JPG, MP4) | Gears, tools, a pipe and a warning light |
| Documents | Office, first floor left | Paper on a desk: a red PDF and a blue Word page, three PDFs to join, or a flatbed scanner | Ring binders, filing cabinet, stapler |
| Share | Post room, ground floor right | A parcel on a scale. The dial shows the size in MB and the limit | Post box, pigeonholes with letters, a paper plane |
| Find | Library, first floor right | An open book under a magnifying glass that enlarges the words searched for | Full shelves, ladder, card drawers |
| Study | Attic, under the roof | A blackboard with today's question, and flash cards on the desk | Graduation cap on a pile of books, school bag |

## What the scene shows

| App state | What happens |
| --- | --- |
| Tool chosen | Its room slides out and its lamp goes to full. The house turns a little to face it. The sky changes to that tool's light |
| Pointer over a room | That room moves out slightly and brightens. Clicking it opens the tool |
| Files dropped | They slide in from the left and queue on the belt |
| No files | The belt is empty |
| A file starts converting | It rides into the machine. The gears and the arrows on the machine turn. Then nothing moves until the file is done. Snow or breeze rests |
| Its check passes | It rides out on the right with its new type on a green label. One soft note if sound is on |
| Its check fails | The original goes back to the left with a red label. The row says why and says the original is safe |
| To Word, Join or Read a scan chosen | The papers on the desk change. A scan opens the lid and the light passes under it once |
| PDFs joined | The three PDFs close into one stack and a clip holds them |
| Size limit moved (Share) | The parcel grows or shrinks, the needle follows and the dial shows the number |
| File fits (Share) | A green tick is stamped on the parcel and the paper plane lifts off |
| Search typed (Find) | The word appears on the page and the magnifying glass moves to it. Up to three matching books slide out of the shelf and glow. No match, no books |
| Answer shown (Study) | The card turns over and the working appears on the blackboard |
| Card remembered | It goes on the finished pile. After the last one, the cap is thrown in the air once |
| Season changed | The sky fades to the other season in 1.6 s. Snow fades from the roof while flowers and ivy grow, or the reverse |
| Person away for 45 s, window hidden or not in focus | Snow or breeze slows to a stop, then nothing is drawn |

## Seasons

| | Winter | Summer |
| --- | --- | --- |
| Symbol | Snowflake | Sun |
| Ground and house | Snow on roof, sills, pines and chimney, icicles, a snowman | Meadow, ivy, flower boxes, bushes, sunflowers, a deck chair |
| Air | Falling snow and chimney smoke | Dandelion seeds and three butterflies by day, fireflies in Find's night |
| Panel edge | Snow on the sill | A garland of leaves and flowers |
| Text on the scene | White | Ink by day, white in Find's night |
| Sound | Low wind | A lighter breeze |

- Winter is the default. The choice is remembered between launches.
- Snow is part of winter. There is no switch for it.
- Layout, controls, rooms and words are the same in both seasons.
- A season is data: five skies, light colours, one group of things around the house and one kind of air. A third season must fit that shape or wait.

## Layers, back to front

1. Sky picture. One ready-made image per tool and season in `design/skies/`. Decode it first, then fade it in over 1.6 s. Never paint it while the app runs: that took about a second and froze the window.
2. Tool name, very large.
3. Far air, on a 2D canvas.
4. The house, on a transparent WebGL canvas. It covers part of the tool name, which gives the scene its depth.
5. Near air, on a 2D canvas.
6. Menu, header and panel, in normal HTML.

## Air: snow, seeds, fireflies

- Calm: slow, slight sideways drift, a few large soft shapes close to the viewer. The pointer moves the air a little. Never a storm.
- 30 frames a second, at most 260 flakes or 64 seeds or 54 fireflies, drawn from small ready-made sprites.
- It moves only while the person is there. It rests after 45 s without input, when the window loses focus or is hidden, and during every job. It eases to a stop in about 4 seconds.
- If it runs below 22 frames a second, use fewer.
- It never settles on or blurs text.

## Tokens

| Tool | Room colour | Winter light | Summer light |
| --- | --- | --- | --- |
| Convert | `#ea8d66` | Ember sunset | Golden afternoon |
| Documents | `#e6b548` | Pale gold dusk | Clear morning |
| Share | `#3fae95` | Green aurora | Bright noon |
| Find | `#5a86d2` | Moonlit blue | Moonlit night |
| Study | `#e39bac` | Rose dusk | Pink dawn |

The colour is on the room's walls, not on the controls. Controls are the same in every tool, so nothing has to be learned twice.

| Token | Value |
| --- | --- |
| Ink, for text and main buttons | `#1c2334` |
| Quiet text | `#5b5a5e` |
| Panel, soft fill, lines, fields | `#fff5e4`, `#f3e5cd`, `#e6d6bb`, `#fffdf8` |
| Passed, failed | `#17633d`, `#a3202a`, always with words |
| Highlight in search | `#ffd48a` |
| Display type | Shippori Mincho 500 and 700: tool name, panel titles, large numbers, questions |
| Text type | Instrument Sans 400 to 700: everything else |
| Sizes | 14, 16, 17, 24, 52. Tool name: 27% of window height, or the width that is free |
| Space | 4, 8, 12, 16, 24, 32 |
| Corners | Panel 22, main button 14, fields 12, menu fully round |
| Height | At least 44 for anything you click, 54 for the main button |

Ship both fonts with the app, with their licence files. Bangla file names need a font with Bangla letters as a fallback.

## Layout

- The panel is 392 wide, at the bottom right. The menu is bottom left. The house stands between them.
- Smallest window: 960 x 640. Under 740 high, use the compact spacing from the preview. If content is taller than the panel, it scrolls inside and the main button stays in view.
- One main button per screen. It names what will happen, with the number: "Convert all 3".

## Every screen

Each one needs all of its states designed, built and in the screenshot tests. The preview has everything except the rows marked *new*.

| Screen | States |
| --- | --- |
| Convert | Nothing yet, files ready, converting, checking, some failed with a next step, all ready |
| Documents: To Word | Pick a file *new*, working *new*, report of what was kept, pages to check |
| Documents: Join | Order the files, joined and checked |
| Documents: Read a scan | Pick a scan *new*, text with unclear words marked, copied |
| Share | Choose a limit, shrinking, ready to send, cannot get that small *new* |
| Find | Pick folders *new*, indexing with a count *new*, results, nothing found with a suggestion |
| Study | Question, answer with working, done for today, no cards yet *new* |
| Study: Cards | All cards *new*, one card on paper *new* |
| Study: Practise | Question *new*, right *new*, wrong with the steps *new* |
| Study: Deadlines | None yet *new*, what is due *new* |
| Do something (Ctrl K) | Suggestions, filtered, nothing matches |
| First run *new* | One sentence, which engines were found, "Bring something in". No tour |
| Settings *new* | Save location, sound volume, season, app limits, assignment name pattern, engines and licences |
| History *new* | Past jobs with result and "Open folder", empty |
| Missing engine *new* | What it is needed for, how to get it, what still works without it |

## Motion

- A click gets a visible answer within 100 ms. Motion never blocks input.
- Rooms, house and parcel move on springs that end. The camera eases in once at start-up.
- Changing tools is one gesture: room, sky, tool name and panel start together and settle in that order.
- Panel content rises 12 px and fades in over 0.6 s when the tool changes. Changes inside a tool are immediate.
- Progress bars show real progress. If the engine gives no number, say what it is doing instead.

## Sound

Off until asked for. A low wind in winter, a lighter breeze in summer, one soft note when a file passes and two when the job is done. Made in code, so there are no recordings to license. It stops with the window.

## Words

- Speak like a calm person helping, in short plain sentences: "2 of 3 are ready", not "Batch completed with errors".
- Say what happened, what is safe and what to do next: "Not saved, because only 12 s of 6 min played. Your original is safe."
- Never call a lossy result perfect. Never blame the person. No exclamation marks.

## Access and reduced motion

- There is no motion switch in the app. When Windows asks for reduced motion, the app follows it at once: no air, springs or fades, with every feature and the full picture kept.
- Everything works by keyboard with a visible ring. Enter does the main action. Arrow keys move in the menu. Esc closes. Focus never jumps to the top after a change.
- The season buttons are named Winter and Summer for screen readers. The canvases are hidden from them, because the menu does everything the house does.
- Each change of state is announced once. Colour never carries meaning alone.
- Text on the scene measures at least 4.5 to 1 in both seasons and all five lights.

## Rendering

- React Three Fiber with `frameloop="demand"`. Call `invalidate()` only while a spring is moving. The air has its own loop and never triggers the house.
- WebGL, one shadow-casting light, no post-processing, no reflection maps. Lamplight inside the rooms is worked out once per corner when the house is built and stored in the mesh, so five lit rooms cost no lights. The preview shows how.
- Merge everything that does not move on its own into one mesh per room, one for the shell and one per season, coloured per corner. Only the parts that move or carry text are separate.
- Words and numbers in the scene (file types, dial, book, blackboard) are drawn on small canvases with the app's own fonts, and only when they change. The same facts are always in the panel as real text. Start the pixel ratio at 1.5 or the screen's own, whichever is lower, and drop it in steps to 0.75 when frames are slow.

## Avoid

Heavy snow, storms, Christmas decoration, music, a third season before these two are finished, frosted-glass cards, glowing gradients behind text, a second hero object, and any effect that hides the work. If it does not show a state or add to the calm, leave it out.
