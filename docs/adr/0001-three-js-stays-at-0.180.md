# 1. Three.js stays at 0.180

Decided on 29 December 2026.

**Context.** `design/preview.html` is the approved look, and it uses Three.js 0.180. The newest release is 0.188. Its migration guide says that releases 181 and 188 change how rough materials and sky light look, and that 182 replaces the soft shadow type the preview uses.

**Decision.** Pin `three` and `@types/three` to 0.180.0 exactly.

**Why not the newest.** The house would no longer match the picture that was approved, and every material would need tuning again. Nothing in the newer releases is needed here.

**Cost.** No fixes from newer releases. Moving on later means comparing all ten views with the preview again.
