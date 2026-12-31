# 22. What counts as a secret

The spec says that an assignment is packed without secrets. It does not say what a secret is. A student who sends a key for a cloud account to a teacher, or puts it on a portal, may pay for what strangers do with it.

**Quintray leaves out what is a secret by its name or by its beginning, and says why.** The person sees the list before anything is packed and can put each file back.

| Found by | What |
| --- | --- |
| Name | `.env` and `.env.local`, but not `.env.example`. `.pfx`, `.p12`, `.jks`, `.keystore`, `.kdbx`. `.netrc`, `.git-credentials`, `.pgpass` |
| Content | `BEGIN … PRIVATE KEY`, and the keys of well-known services, which all begin in a fixed way: `AKIA…` for Amazon, `ghp_…` for GitHub, `sk-…` for AI services |

- **No guessing by chance.** Some tools look for any text that seems random. In a project of a student that finds checksums, test data and lock files. After ten false alarms nobody reads the eleventh.
- **What this misses:** a password in the middle of the code, such as `password = "summer"`. Quintray does not promise to find everything, and the screen says "Quintray looks for", not "Quintray finds".
- **Folders that a program fills by itself** stay at home: `node_modules`, `bin`, `obj`, `target` and `.git` from the spec, and also `.vs`, `.gradle`, `.venv` and `__pycache__`.
- **Links are never followed,** not even when somebody asks. A link can lead to the whole drive, or back into its own folder without an end.
- **The keys in the tests are put together while the tests run.** A finished one in the repository would look real to every scanner.
