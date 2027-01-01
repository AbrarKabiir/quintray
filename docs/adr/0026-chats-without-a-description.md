# 26. Reading chats that nobody has described

WhatsApp and Teams do not say how their exports are built. WhatsApp writes dates the way the phone does.

**Quintray looks at the shape of each line and not at the language of the phone.** The start of a message is three numbers, a time and a sign. The words between them ("at", "in the afternoon", "PM") may be any. Sixteen ways from two phones and many countries are in the test.

Whether 3/4 is in March or in April:

1. A year at the front, or dots or hyphens between the numbers, leave only one way.
2. Otherwise all dates of the chat are read in both ways. The way with fewer impossible days and fewer steps back in time is the right one. A chat of two weeks nearly always decides it.
3. If both fit, the person is asked. Until then the day comes first, as in most countries.

What else follows:

- **A chat must be a `.txt`, and seconds count only in brackets.** Otherwise the log of a server would be a chat.
- **What the program wrote itself is left out,** such as "image omitted". WhatsApp puts a mark that nobody sees in front of it.
- **From a ZIP only the text is read.** Photos and films may make it several gigabytes large.
- **Teams has two forms of Word file,** known from people who wrote programs for them. A file counts as a transcript only if its times go up and begin early. A timetable does not.
- **The time is not part of the searched text.** Somebody who looks for "14" does not look for every afternoon. The index keeps the second of each sentence beside the text.

Only a real export proves all this. That is one of the things the user tries at the end.
