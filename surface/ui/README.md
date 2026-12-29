# Neon Surface UI

The contributor-facing surface is a single React + TypeScript application. It is built with Vite, Tailwind CSS v4 and Framer Motion.

## Development

```powershell
cd surface/ui
npm install
npm run dev
```

## Production build

```powershell
cd surface/ui
npm install
npm run build
```

Vite writes a self-contained static application to `dist/`. The desktop host must load this directory in its single pre-warmed transparent WebView2 plane; it must not create a WebView per card or mode.

## Host bridge

The UI sends typed, declarative messages through `window.chrome.webview.postMessage`. The native host owns all OS access and validates every message before forwarding it to the harness. The browser UI never receives raw screenshots, HWND values, or other native handles.

Current message names are defined in `src/bridge.ts`. The UI can also receive `surface.mode`, `surface.plan`, and `surface.generation` messages from the host.

## Performance and visual rules

- Acrylic blur is a static surface treatment; never animate `backdrop-filter`.
- Framer Motion transitions animate transform and opacity only.
- Keep dock reveal transitions at 160 ms or less.
- Use semantic controls and standard cursors.
- Do not send screenshots through WebView2. Render only bounded, structured context and vector/canvas visualizations.
- Load the generation workspace lazily; keep expensive renderers out of the initial dock path.

The current UI includes an interactive dock, plan and outcome-style cards, item-level undo/tweak affordances, an anchored conversation surface, and a lazy KaTeX/Canvas2D workspace. Native host wiring, dynamic hit testing, and the remaining visual experiences are separate integration work; demo controls are not a claim that those harness actions are connected.
