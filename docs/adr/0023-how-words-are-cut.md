# 23. How words are cut

SQLite can search text, but it has to know where a word ends and which words are the same. Its own rule cuts Bangla words apart at their vowel signs: a search for "মেমোরি" then finds pages that only hold its letters.

**Quintray cuts the words itself, in one place in Rust, and gives SQLite words that are ready.** The index, the question and the marks in the results all use this place. So whatever is found can also be marked.

| Looked at | Why not |
| --- | --- |
| SQLite's rule, with the vowel signs counted as letters | It finds the same, but the marks need a second rule in Rust. Two rules drift apart |
| Every three letters | It also finds the middle of words, but the index is four times as large and takes five times as long |
| A rule of our own as a plug-in for SQLite | It needs `unsafe` calls into C and saves only a little memory |

- **The same word:** large and small letters, accents (`café`, `cafe`), Bangla digits and ours, letters that a font has joined (`ﬁ`), and Bangla letters that can be written in two ways.
- **`next_fit` is two words that stand together.** Somebody who writes `next_fit` finds exactly that, and somebody who writes `fit` finds it too.
- **Chinese, Japanese and Korean signs** are one word each, because there are no spaces between them.
- **What this misses:** the middle of a word. "lock" does not find "deadlock". It finds "locks", because the last word may be unfinished.
- **No word forms.** "running" does not find "run". Rules for that exist for English and would make mistakes in Bangla and in code.
