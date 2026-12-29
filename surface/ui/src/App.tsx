import { AnimatePresence, motion } from "framer-motion";
import { ChevronDown, ChevronUp, Command, Eye, MessageCircle, Mic2, MoreHorizontal, Play, Settings2, Sparkles, Undo2, WandSparkles, X } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { emit } from "./bridge";
import type { VisualSpec } from "./GenerationCanvas";

type Mode = "voice" | "interact" | "conversation";
const GenerationCanvas = lazy(() => import("./GenerationCanvas"));

function App() {
  const [mode, setMode] = useState<Mode>("interact");
  const [dockOpen, setDockOpen] = useState(true);
  const [showPlan, setShowPlan] = useState(true);
  const [showCanvas, setShowCanvas] = useState(false);
  const [generationSpec, setGenerationSpec] = useState<VisualSpec | undefined>();
  const [paused, setPaused] = useState(false);
  const [conversation, setConversation] = useState(false);

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const message = event.data as { type?: string; mode?: Mode; spec?: VisualSpec };
      if (message.type === "surface.mode" && message.mode) setMode(message.mode);
      if (message.type === "surface.plan") setShowPlan(true);
      if (message.type === "surface.generation") { if (message.spec) setGenerationSpec(message.spec); setShowCanvas(true); }
    };
    window.chrome?.webview?.addEventListener("message", onMessage);
  }, []);

  const selectMode = (next: Mode) => {
    setMode(next);
    emit({ type: "dock.mode", mode: next });
    if (next === "conversation") setConversation(true);
  };

  return <main className="surface-root">
    <AnimatePresence>
      {showPlan && <motion.section className="plan-card acrylic" initial={{ opacity: 0, y: 10, scale: .985 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 8 }} transition={{ duration: .16, ease: "easeOut" }}>
        <header className="card-header">
          <div className="status-dot" />
          <span className="eyebrow">READY TO APPLY</span>
          <button className="icon-button quiet" aria-label="More options"><MoreHorizontal size={17} /></button>
          <button className="icon-button quiet" aria-label="Dismiss plan" onClick={() => setShowPlan(false)}><X size={15} /></button>
        </header>
        <h2>Prepare the social launch cut</h2>
        <p className="muted">A short sequence of edits across your open project.</p>
        <div className="plan-steps">
          {[["Trim silent pauses", "Resolve · Timeline"], ["Match cuts to the music beat", "Resolve · Audio track"], ["Add clean captions", "Resolve · Captions"]].map(([label, context], index) =>
            <div className="plan-step" key={label}>
              <span className="step-index">{String(index + 1).padStart(2, "0")}</span>
              <div className="step-copy"><strong>{label}</strong><span>{context}</span></div>
              <button className="text-button" onClick={() => emit({ type: "task.tweak", stepId: String(index + 1) })}>Tweak</button>
              <button className="icon-button quiet" aria-label="Undo item" onClick={() => emit({ type: "task.undo", checkpointId: "step-" + (index + 1) })}><Undo2 size={15} /></button>
            </div>
          )}
        </div>
        <div className="thread-link"><span /><span className="thread-label">Linked to selected timeline region</span></div>
        <footer className="card-footer">
          <span className="muted small">You stay in control</span>
          <div className="footer-actions"><button className="secondary-button" onClick={() => setShowPlan(false)}>Not now</button><button className="primary-button" onClick={() => emit({ type: "task.approve", taskId: "demo-task", revision: 1 })}><Play size={14} fill="currentColor" /> Start plan</button></div>
        </footer>
      </motion.section>}
    </AnimatePresence>

    <AnimatePresence>
      {showCanvas && <motion.section className="generation-card acrylic" initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 10 }}>
<<<<<<< HEAD
        <div className="canvas-head"><div><span className="eyebrow">WORKSPACE</span><h2>Explore an idea</h2></div><button className="icon-button" onClick={() => setShowCanvas(false)}><X size={16} /></button></div>
        <Suspense fallback={<div className="canvas-loading">Preparing workspace…</div>}><GenerationCanvas /></Suspense>
=======
        <div className="canvas-head"><div><span className="eyebrow">WORKSPACE</span><h2>Explore an idea</h2></div><button className="icon-button" onClick={() => setShowCanvas(false)}><X size={16}/></button></div>
        <Suspense fallback={<div className="canvas-loading">Preparing workspace…</div>}><GenerationCanvas initialSpec={generationSpec} /></Suspense>
>>>>>>> f852776f3de8954432ef6ffda5e7454c2129815a
      </motion.section>}
    </AnimatePresence>

    <AnimatePresence>
      {conversation && <motion.aside className="conversation-popover acrylic" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 6 }}>
        <Sparkles size={15} /><span>Here’s how these two sections connect.</span><button className="icon-button quiet" onClick={() => setConversation(false)}><X size={14} /></button>
      </motion.aside>}
    </AnimatePresence>

    {paused && <motion.div className="yield-cue" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>Move mouse to pause</motion.div>}

    <motion.nav className="dock-wrap" aria-label="Neon controls" initial={false} animate={{ y: dockOpen ? 0 : 52 }} transition={{ duration: .16, ease: "easeOut" }}>
      <button className="collapse-handle" aria-label={dockOpen ? "Collapse dock" : "Expand dock"} aria-expanded={dockOpen} onClick={() => { setDockOpen(!dockOpen); emit({ type: "dock.visibility", visible: !dockOpen }); }}>
        {dockOpen ? <ChevronDown size={13} /> : <ChevronUp size={13} />}
      </button>
      <div className="dock acrylic" data-mode={mode}>
        <div className="brand-mark"><span className="brand-glyph">n</span></div>
        <div className="dock-divider" />
        <button className={mode === "voice" ? "mode-button active" : "mode-button"} aria-pressed={mode === "voice"} onClick={() => selectMode("voice")}><Mic2 size={17} /><span>Voice</span></button>
        <button className={mode === "interact" ? "mode-button active" : "mode-button"} aria-pressed={mode === "interact"} onClick={() => selectMode("interact")}><Command size={17} /><span>Interact</span></button>
        <button className={mode === "conversation" ? "mode-button active" : "mode-button"} aria-pressed={mode === "conversation"} onClick={() => selectMode("conversation")}><MessageCircle size={17} /><span>Conversation</span></button>
        <div className="dock-spacer" />
        <button className="utility-button" aria-label="Open generation workspace" onClick={() => setShowCanvas(!showCanvas)}><WandSparkles size={16} /></button>
        <button className="utility-button" aria-label="Perception context" onClick={() => setPaused(!paused)}><Eye size={16} /></button>
        <button className="utility-button" aria-label="Settings"><Settings2 size={16} /></button>
      </div>
    </motion.nav>
    <div className="demo-controls"><button onClick={() => setShowPlan(!showPlan)}>Plan</button><button onClick={() => setShowCanvas(!showCanvas)}>Canvas</button><button onClick={() => setConversation(!conversation)}>Conversation</button></div>
  </main>;
}
export default App;
