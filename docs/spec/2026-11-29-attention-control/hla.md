# Architecture

Reuse the native floating-control model in `crates/pitwall-app/src/float/` and
its current attention/approval sources. Change presentation and interaction
boundaries rather than create another attention inbox or terminal renderer.
Inspect the running implementation's source and headless screenshots first.

Keep the collapsed control minimal. Separate expanded question/action content
from optional terminal detail; reuse the terminal view's normal font, clipping
and focus handling where detail is needed. Preserve app activation and agent
selection behavior. User-specific preferences stay in the established UI state.

Validate through native headless interactions and before/after dark/light
screenshots; no visible test windows or real user terminal input.

Concrete dimensions and focus/visibility rules are in [design.md](design.md).
Neutral original captures are retained in [images/before](images/before/);
updated captures are in `docs/reference/images/attention/`.
