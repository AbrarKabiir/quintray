# 36. Shadows are not kept at rest

With all five rooms open and 10,000 cards, the window at rest needed 301 and 306 MB. The limit is 300 MB (ADR 10).

| Way | Memory after a walk through all rooms | Against |
| --- | --- | --- |
| As it was | 286 to 307 MB in eight runs | Over the limit now and then |
| One thread that paints, `--num-raster-threads=1` | 279 to 301 MB in four runs | Nothing that can be told from chance |
| A smaller young heap for the script | 287 and 293 MB | The same |
| Asking the engine for memory with its own signal | no change | It gives nothing back |
| `MemoryUsageTargetLevel` of WebView2 | not tried | It moves memory to the disk. The number would be smaller, and waking up slower |
| Smaller shadows | not tried | The edges would look different |
| The shadows are given back while nothing moves | 283 to 294 MB in five runs | They have to be made again with the next frame |

**After three seconds without a frame, the picture of the shadows is freed.** It takes 19 MB, and it is only needed to draw. The next frame makes it again, so nobody sees a difference, and a test compares the picture before and after.

On larger screens it helps as well: 403 MB instead of 423 at 1920 x 1080, and 445 MB instead of 472 at 2560 x 1440. The frames stay at 59.9 a second.

The pictures on the book and on the cards of the attic became smaller too, without a visible change.
