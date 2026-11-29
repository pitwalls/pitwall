# Presentation and behavior

The collapsed indicator is 184 × 40 logical pixels, plus the existing 14px
transparent shadow margin. It contains the oldest waiting agent’s logo, an
attention count and an expansion chevron. Its tooltip identifies the agent,
project and request. Sent/error states retain their plain-language feedback.
The indicator never takes the keyboard. Clicking expands; dragging preserves
its saved anchor. It has no small approval targets or squeezed terminal.

The expanded panel defaults to 640px wide (480px minimum, 1100px maximum),
with the existing header navigation, collapse control and action buttons.
Structured request text leads. Terminal context uses a native 13px monospace
font with 20px rows, without scaling the full terminal. Summarized requests
show six readable rows initially, with More context/Less context; other
questions keep their prompt and keyboard interaction. Open in Pitwall remains
a direct path to the complete terminal. Resize presets remain available.

The existing state machine owns oldest-first routing, yes/no prompt rechecks,
extension questions and reply fields, next/previous navigation, keyboard
ownership, focus return, hidden-app visibility and display anchors. Expansion
still deliberately grants the panel keyboard access; appearing/collapsing does
not activate the main app. No new preferences or independent attention queue
are introduced. Existing saved panel dimensions are clamped to readable bounds.
