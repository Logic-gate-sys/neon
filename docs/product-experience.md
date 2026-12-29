# Neon product experience

This document defines the user-facing product direction. It is an acceptance
reference for the surface implementation, not a description of the current
prototype.

## Product shape

Neon is a system-wide intelligence layer above the operating system. It is
not a conventional desktop application, a chatbot window, or a set of modal
workflow dialogs. It works in the context of the applications and material
already on the user's desktop.

The primary surface is a hideable, native-feeling floating Layer Dock. It
should be subtle when idle, available across the desktop, and dismissible or
collapsible without taking ownership of the user's workspace. It must not
require a terminal, developer console, or visible technical runtime.

The dock presents three peer interaction modes:

- **Voice** — speak intent and receive concise spoken or visual feedback.
- **Interact** — point, select, manipulate, and work visually with the
  application and its content.
- **Conversation** — grounded contextual dialogue about the current work.

Application shortcuts, utilities, and settings are secondary dock affordances;
model management is not a fourth interaction mode.

## Six essential experiences

### 1. Perception and context

Show cross-application relationships in the workspace itself. The reference
experience connects a highlighted passage in a PDF to the corresponding
material in a creative application. Show focus rings, linking threads and a
Before/After ghost preview. A single compact status pill explains what Neon
is previewing and offers Apply or Cancel.

Acceptance criteria:
- Context is anchored to actual selected windows and content, not a generic
  chat transcript.
- Related objects can be highlighted across applications.
- Changes are previewed before committing.
- The overlay does not obscure the underlying application unnecessarily.

### 2. Reasoning and planning

Present a plain-language plan beside the active application and its timeline.
The reference uses a compact task card with a small number of understandable
steps and clear Edit and Start plan actions.

Acceptance criteria:
- Plans are grounded in the active app and observed material.
- Users can edit a step before execution.
- The plan is an overlay/card in context, not a separate chat page.
- Technical model, API, node graph and confidence metadata stay out of the
  everyday view.

### 3. Execution and verification

Keep the application in view while Neon performs approved work. Show distinct
completed, editable and currently-running states. Provide per-item Undo and
Tweak, a clear pause/stop affordance, and live Voice access.

Acceptance criteria:
- Physical user input immediately yields control and pauses automation.
- Every action has an honest state: previewing, working, verified, or failed.
- Undo is scoped to an individual reversible action when possible.
- Verification reports observed outcomes, not merely that a command returned.

### 4. Generation

Open an interactive visual workspace beside the source material. The reference
shows a PDF concept linked to a live simulation: changing a parameter updates
both a plot and a physical diagram. Include Explore, Derive and Animate modes
and a compact anchored inquiry.

Acceptance criteria:
- Visuals are interactive artifacts, not images pasted into chat.
- Variables are linked bidirectionally where meaningful.
- The workspace is loaded on demand and released when closed.
- Source material remains visible and connected to the generated artifact.

### 5. Learning and onboarding

When an application is unfamiliar, Neon should combine documentation, observed
UI structure and user-approved demonstrations to form a tentative workflow.
Show learned controls as a simple visual relationship map only when that view
helps explain the learning process. Ask the user to Keep or reject a proposed
shortcut or behavior.

Acceptance criteria:
- Learning is based on user-authorized observations and feedback.
- Proposed learned behavior is reviewable and rejectable.
- Neon does not silently turn uncertain observations into autonomous actions.
- The user-facing experience avoids exposing raw internal node graphs unless
  the user deliberately opens an explanatory view.

### 6. Layer Dock and anchored conversation

The dock is a compact floating control surface, not a centered welcome dialog.
It provides the three modes, a collapse/expand handle, and restrained
application/utility affordances. Conversation appears as a short contextual
popover anchored to the relevant selection or application region.

Acceptance criteria:
- The dock is available without stealing focus from the active application.
- It can collapse to a small handle and reappear predictably.
- Mode selection opens the relevant contextual interaction rather than
  terminating the dock process.
- Conversation is one peer mode, never the default full-screen workspace.

## Shared interaction rules

- Direct targeting: users can point to the relevant window, region or object.
- Before/After: proposed changes can be inspected before Apply.
- Bidirectional links: changing a linked variable updates its visual peers.
- Physical yield: user mouse or keyboard activity pauses Neon immediately.
- Per-item Undo/Tweak: users can reverse or refine individual outcomes.
- Honest state: show previewing, working, verified, paused and failed states.
- Anchored inquiry: questions appear beside the relevant object in a compact
  single-line popover.

## Visual and implementation direction

The surface should be calm, clear and native-feeling, with restrained
translucency, strong hierarchy and compact contextual cards. It should use
the desktop as its canvas. Avoid generic chatbot layouts, oversized centered
windows, dense explanatory paragraphs, default system-control styling, and
developer-facing labels.

The Windows implementation should move toward a native overlay plane with
non-activating/click-through regions where appropriate, custom-rendered dock
and overlays, and an on-demand rich visual host. The current Win32 dialog
prototype is not the target design and must not be treated as the finished
Layer Dock.

## Current implementation gap

The current prototype uses standard Win32 controls in a centered entry window,
then opens separate target selection and approval dialogs. It is not a
persistent contextual overlay and does not implement the six experiences
above. The executable previously opened a console window and relied on
console output for status; the native GUI launch path is being corrected.
The next surface milestone must replace the dialog-first entry flow rather
than merely restyle its buttons.


## Visual system and composition

The reference screens use the desktop and the user's real applications as the
primary canvas. Neon should feel like a thin, quiet layer above that work.
These are implementation constraints, not optional decoration.

### Surface language

- Use a dark, neutral graphite surface with restrained translucency and a
  subtle edge/shadow. The underlying app must remain visually dominant.
- Use one restrained cool accent for active targeting, links and primary
  actions. Reserve success, warning and failure colors for actual state.
- Use the Windows system typeface (Segoe UI / Segoe UI Variable) and familiar
  iconography. Avoid developer-style monospace labels in normal use.
- Keep a consistent 8 px spacing rhythm, compact cards, generous internal
  padding and softly rounded corners.
- Avoid large gradients, neon glow effects, dense borders, dashboard grids,
  oversized headings and explanatory paragraphs.
- Technical metadata such as provider IDs, accessibility node IDs, model
  confidence and raw graph edges belongs in diagnostics, never in the
  everyday surface.

### Layer Dock composition

The dock is a single floating horizontal capsule near the lower desktop edge.
Its three equal-weight mode controls are Voice, Interact and Conversation.
A small collapse handle reduces it to a compact re-open affordance. Secondary
system/app shortcuts and settings sit apart from the three mode controls.
The dock must not cover the active application's primary controls and must
not steal focus merely by appearing.

The dock is a persistent surface. Choosing a mode changes the active
interaction state; it must not destroy the dock process and recreate a
different window for every step. Mode selection should open a contextual
surface anchored to the active app, selected object or pointer location.

### Six screen compositions

1. **Perception & Context** — keep the source PDF and creative application
   visible. Draw a restrained thread from the selected passage to its related
   clip or timeline object. Use focus rings and translucent Before/After
   ghost overlays. A single compact pill near the top of the affected app
   reports the preview and offers Apply / Cancel. Do not put the relationship
   in a chat transcript.

2. **Reasoning & Planning** — place a compact card beside the active timeline
   or work region. Show a short natural-language title and roughly three
   ordered, editable steps. The card has Edit and Start plan actions. It must
   not cover the timeline or turn into a full-screen task wizard.

3. **Execution & Verification** — keep the target application visible and
   show a small contextual progress card near the affected region. Each row
   has a clear completed, active, waiting or failed state. Completed reversible
   items expose Undo; editable items expose Tweak. Pause/Stop and Voice remain
   reachable from the dock. User input immediately yields control.

4. **Generation** — place an on-demand interactive workspace beside the source
   document or selected material. Explore, Derive and Animate are peer tabs.
   Parameter controls, plots and diagrams update together; source variables
   can be targeted directly. A one-line inquiry popover stays anchored to the
   selected concept. Close the workspace to release its resources.

5. **Learning & Onboarding** — show a simple visual relationship between
   demonstrated controls only when it helps the user understand a proposed
   workflow. Keep the map quiet and legible; do not expose raw internal node
   graphs. Ask the user to Keep or reject the proposed shortcut or behavior.

6. **Layer Dock & Anchored Conversation** — keep the dock visible and show
   Conversation as a compact popover beside the relevant selection or app
   region. It can show a short answer and a single-line follow-up field. It is
   not a standalone chat window and does not take over the desktop.

### Interaction and state grammar

- **Previewing**: changes are visible as ghosts/highlights and are not yet
  committed.
- **Working**: the active item is identified in context; the rest of the app
  remains usable.
- **Verified**: the result is confirmed by observation. Do not use this label
  just because an API call returned successfully.
- **Paused / yielded**: physical mouse or keyboard input pauses automation
  immediately and makes the user's control explicit.
- **Failed**: identify the affected item and offer a safe retry, Undo or
  dismissal when available.

Every destructive or externally visible action needs a reviewable preview.
Undo and Tweak belong beside the individual result, not in a global log.
Dismissal never implies approval. The dock, cards and popovers must remain
usable with keyboard navigation and screen readers.

### Runtime and launch behavior

The native surface is an independent user-facing process boundary. It must
start without a terminal, remain responsive if an AI provider or worker is
unavailable, and never expose worker stdout/stderr as a user interface.
Diagnostics go to a user-local log. Model downloads and other long-running
operations report progress, cancellation and completion inside the surface.
The user should be able to launch Neon by double-clicking its quiet launcher.

## UI acceptance gate

The existing floating dock redraw is only the first surface correction. It
does not yet satisfy the product experience. Do not describe the UI as complete
until all of the following are true:

- [ ] Persistent dock with collapse/re-open behavior and non-activating display.
- [ ] No centered mode, target-selection, approval or result dialogs in the
  normal interaction path.
- [ ] Contextual target selection and plan review cards over the real app.
- [ ] Before/After previews and cross-application visual linking.
- [ ] Per-item execution states, Undo/Tweak and immediate physical yield.
- [ ] Anchored Conversation and on-demand Generation workspace.
- [ ] Learning review with explicit Keep / reject.
- [ ] Native model download progress, cancellation and completion.
- [ ] Quiet launch path verified on a clean Windows machine.
