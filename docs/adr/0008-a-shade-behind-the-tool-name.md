# 8. A shade behind the tool name

Decided on 29 December 2026.

**Context.** DESIGN asks for a contrast of at least 4.5 to 1 for text on the scene in all ten lights. The approved skies are too pale for the big white word. In winter, 74% of the pixels behind "Documents" were below that, and the worst were near 1.5 to 1. All smaller words passed.

**Decision.** The word brings a soft shade with it, in the colour of its own light: brown for the gold dusk, plum for the rose dusk, a pale tint on summer days. Its strength is data in `seasons.ts`, next to the other colours of a light. The sky pictures stay as they are.

**What else was possible.**

- Darken the whole upper sky. It meets the rule too, but at the needed strength the dusk turned dull, also on the side without a word.
- Call the word "large text", which needs only 3 to 1 in WCAG. That would have changed the rule in DESIGN.
- An outline or a hard shadow around the letters. It looks like a sticker.

**How it is measured.** `tests/screens/access.spec.ts` looks at every pixel in the box around each word, in five window sizes, without the falling snow. One pixel in a hundred may be worse, because a star or the edge of a snowy ridge is not what decides whether a word can be read.

**In the same step.** The frame of the select fields had 1.7 to 1 against the panel, as in the preview. It is darker now (`#98835d`, 3.4 to 1).
