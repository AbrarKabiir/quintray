# 19. Limits are data, and a limit can be a width

"Make it fit" needs to know what the portal, WhatsApp or Instagram accept. The apps change that without asking us, and a limit that is built into the program would be wrong until the next release.

**So the limits lie in `limits.json` in the data folder.** The settings screen and the command line read the same file. A file that makes no sense counts as no file, and the built-in list comes back.

**A limit is a size, a width, or both.** The spec had only sizes. Instagram has none worth mentioning, but it makes every photo at most 1080 pixels wide. Whoever does that with care beforehand decides how it looks. The plan first said "longest side". That would be wrong here: an upright photo of 1080 x 1350 is allowed.

What the built-in list says, looked up on 31 December 2026:

| Place | Limit | Where from |
| --- | --- | --- |
| University portal | 10 MB | The example in the spec. Every portal has its own, so the first thing to edit |
| WhatsApp | 64 MB | WhatsApp help: videos on a slow connection. 100 MB on a fast one, 2 GB for documents |
| Instagram | 1080 pixels wide | Instagram help |
| Facebook | 2048 pixels wide | Pages on facebook.com that are not its help pages. Its real limits, such as 10 GB for a video, do not matter here |
| Teams | 100 MB | Microsoft Learn: files in a chat |
| Email | 20 MB | **Not looked up.** Many services say 25 MB, and a file grows by a third when it is sent. A careful guess |

- A MB is a million bytes here. Some programs count 1,048,576 for the same word. The smaller number is right for both.
- WhatsApp makes photos and videos smaller itself, unless they are sent as a document. Quintray cannot change that.
