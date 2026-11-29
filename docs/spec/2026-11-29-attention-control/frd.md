# Compact attention control

Requested by the owner on 2026-11-29, alongside customizable top/bottom bars.

When Pitwall is behind another app or not visible, its attention control should
ask for little screen space. The current button is too large, and its embedded
terminal is visually poor. Rework the collapsed button and expanded surface.

- A compact, legible attention indicator shows whether someone needs the user.
- Expansion clearly identifies the agent and requested action, with useful
  approval/reply controls and a clear way to open the full Pitwall terminal.
- Any terminal preview is deliberately sized for readable text, not a tiny full
  terminal squeezed into the button. Preserve necessary terminal context and
  interaction; do not regress answering while Pitwall is hidden.
- Keep placement/multiple displays, light/dark themes, keyboard behavior and
  visibility/collapse state consistent. Do not unexpectedly steal focus.
