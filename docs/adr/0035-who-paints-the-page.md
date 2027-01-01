# 35. Who paints the page

With four rooms open, the window at rest needed 322 MB on a screen of 1366 x 768. The limit is 300 MB (ADR 10). A look into the browser engine showed that the folders, the index and the page need little. The process for the graphics chip grew by 60 to 80 MB at each change of room, and kept about 20 MB of that for good.

| Way | Memory in Find | Against |
| --- | --- | --- |
| As it was | 302 to 322 MB | Over the limit |
| A smaller allowance for the chip, `--force-gpu-mem-available-mb=64` | 302 MB | Hardly changes anything |
| Fewer samples for each point, `--gpu-rasterization-msaa-sample-count=0` | 301 MB | The same |
| The processor paints words and buttons, `--disable-gpu-rasterization` | 289 MB, and it does not grow | The processor has more to do when the page changes |
| A lighter house with smaller shadows | not tried | It would look worse for everybody |
| A higher limit | nothing to do | The limit is a promise |

**The processor paints the words and buttons of the page.** They change seldom. The house is still drawn by the graphics chip, and so is the last step, which puts all layers together.

What it costs was measured, and nothing is slower: 59.9 frames a second as before, and the snow needs 0.7% of the processor. In 0.2 it was 0.8%.
