# 10. What the targets in SPEC section 6 measure on this PC

Measured on 30 December 2026 on a release build. Two targets of the spec did not fit what was measured. Both were changed on the same day, see "What was decided".

**The PC.** Six cores, UHD 730, a screen of 1366 x 768. `npm run measure` repeats everything below in about six minutes. For some of it nobody may touch the window, and the test waits until that is so.

| Promise | Target | Measured |
| --- | --- | --- |
| The house is smooth at 1920 x 1080 | 60 frames a second | 59.9 on average, slowest frame 35 ms |
| Changing tools never blocks | under 50 ms | under 1 ms |
| The air is cheap | under 1 ms a frame, under 3% processor | 0.27 ms and 0.8% (snow), less for seeds and fireflies |
| At rest | no frame, under 1% processor | no frame, 0.1% |
| Memory at rest, WebView2 included | under 300 MB, now under 500 MB on larger screens | 262 to 278 MB on this screen. About 410 MB at 1920 x 1080 and 490 MB at 2560 x 1440 |
| A usable window | within 2 s | 0.4 to 0.5 s. The very first start takes 0.7 s |
| The 3D comes after the controls | always | 0.35 s after them |
| The scene does not slow a batch of 200 photos | within 3% | 1.5% longer |
| The scene does not slow one video | within 3%, now one second at most | 0.9 s longer, whatever the length |

**Why one video takes longer.** While the house moves, everything that converts runs at about half speed, also when only the processor works. The graphics chip has no memory of its own and shares the power of the processor. A frame without a single pixel already costs a quarter of the speed, so what counts is how long something moves. A job pays 0.5 s for the file that rides into the machine and 0.3 s for the snow that comes to rest. That is 9% of a job of 10 seconds, 3% of one of 30 seconds and 0.2% of a lecture of 48 minutes.

**What was changed to get here.**

- A spring now ends when less than a third of a pixel is left to go. The ride draws for 1.7 s and not for 2.8 s, and looks the same.
- During a job the belt follows the list when nothing has changed for a second, three times in a batch, and otherwise every 20 seconds. Without this the house never came to rest, and 200 photos took 7.4% longer. What the person does still shows at once, and so do the first ride and the end.
- During a job the shadows are drawn in every third frame.

**Memory.** An empty WebView2 window already needs 109 MB. The rest is mostly pictures as large as the window: the sky, the ground, the house with its smooth edges, and two layers of snow. So it grows with the screen. The promise was to be measured on this PC, where it holds.

**What was decided.** The first targets were guesses, made before there was anything to measure.

- **One second at most for each video**, and no longer 3%. The cost is the same for every length, so a share says little: it fails a short clip and would allow a lecture to lose more than a minute. A batch of photos keeps its 3%, because there the house could move all the time. The other ways were to draw the ride at 30 frames a second, or to make it shorter than in the preview. Both would show, for less than a second.
- **Under 300 MB at 1366 x 768, and under 500 MB on larger screens**, tested up to 2560 x 1440. The other way was smaller skies, which would look soft on exactly these screens.

  The first version of this page said 450 MB for the largest screen. That was wrong: a test for it measured 528 MB. So the two layers of snow now have no more points than a full HD screen, and are stretched on a larger one. Snow is soft, and nobody sees it. The limit stayed where it was.

  In 0.2 it was too much again: 490 to 510 MB, and once 735 MB. The largest part is the house, because the graphics chip keeps every point of it four times for smooth edges. On screens larger than full HD it is now drawn with a fifth fewer points in each direction. That is 424 to 430 MB in six runs. In a picture of 2560 x 1440 the house looks the same. The other way was to give up the smooth edges, and that would show on every roof line.

**Not measured.** A start right after Windows has started, which is slower, because nothing is in memory yet.
