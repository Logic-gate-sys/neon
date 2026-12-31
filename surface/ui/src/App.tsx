import { AnimatePresence, motion } from "framer-motion";
import { ChevronDown, ChevronUp, Command, Eye, GraduationCap, Layers3, MessageCircle, Mic2, Settings2, Sparkles, WandSparkles, X } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { emit } from "./bridge";
import type { VisualSpec } from "./GenerationCanvas";

type Mode = "voice" | "interact" | "conversation";
type Capability = "context" | "planning" | "execution" | "generation" | "learning";
const GenerationCanvas = lazy(() => import("./GenerationCanvas"));

const capabilities: { id: Capability; label: string; detail: string }[] = [
  { id: "context", label: "Perception & context", detail: "Understand the apps, documents and regions relevant to your current task." },
  { id: "planning", label: "Reasoning & planning", detail: "Turn your intent into a clear, reviewable sequence of actions." },
  { id: "execution", label: "Execution & verification", detail: "Carry out approved steps, verify outcomes and keep undo available." },
  { id: "generation", label: "Interactive generation", detail: "Create visual, mathematical and interactive workspaces beside your content." },
  { id: "learning", label: "Learning & onboarding", detail: "Learn unfamiliar workflows from documentation, observation and your feedback." },
];

function App() {
  const [mode, setMode] = useState<Mode>("interact");
  const [dockOpen, setDockOpen] = useState(true);
  const [capability, setCapability] = useState<Capability>("context");
  const [panelOpen, setPanelOpen] = useState(false);
  const [showCanvas, setShowCanvas] = useState(false);
  const [generationSpec, setGenerationSpec] = useState<VisualSpec | undefined>();

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const message = event.data as { type?: string; mode?: Mode; spec?: VisualSpec };
      if (message.type === "surface.mode" && message.mode) setMode(message.mode);
      if (message.type === "surface.plan") { setCapability("planning"); setPanelOpen(true); }
      if (message.type === "surface.generation") {
        if (message.spec) setGenerationSpec(message.spec);
        setShowCanvas(true);
      }
      if (message.type === "surface.context") { setCapability("context"); setPanelOpen(true); }
      if (message.type === "surface.learning") { setCapability("learning"); setPanelOpen(true); }
    };
    window.chrome?.webview?.addEventListener("message", onMessage);
    return () => window.chrome?.webview?.removeEventListener("message", onMessage);
  }, []);

  const selectMode = (next: Mode) => {
    setMode(next);
    emit({ type: "dock.mode", mode: next });
    if (next === "conversation") { setCapability("context"); setPanelOpen(true); }
  };

  const selectCapability = (next: Capability) => {
    setCapability(next);
    setPanelOpen(true);
    if (next === "generation") setShowCanvas(true);
    emit({ type: "surface.capability", capability: next });
  };

  const activeCapability = capabilities.find(item => item.id === capability)!;

  return <main className="surface-root">
    <AnimatePresence>
      {panelOpen && <motion.aside className="context-panel acrylic" initial={{ opacity: 0, y: 12, scale: .985 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 8, scale: .99 }} transition={{ duration: .18 }}>
        <header className="panel-topline">
          <div className="live-state"><i /> NEON LAYER</div>
          <button className="icon-button" aria-label="Close panel" onClick={() => setPanelOpen(false)}><X size={16}/></button>
        </header>
        <div className="panel-heading">
          <span className="eyebrow">CAPABILITY / {String(capabilities.findIndex(item => item.id === capability) + 1).padStart(2, "0")}</span>
          <h1>{activeCapability.label}</h1>
          <p>{activeCapability.detail}</p>
        </div>
        <div className="capability-list">
          {capabilities.map((item, index) => <button key={item.id} className={item.id === capability ? "capability-row selected" : "capability-row"} onClick={() => selectCapability(item.id)}>
            <span className="capability-number">{String(index + 1).padStart(2, "0")}</span>
            <span>{item.label}</span>
            <span className="capability-arrow">↗</span>
          </button>)}
        </div>
        <footer className="panel-foot"><span>Grounded in your current desktop context</span><span className="privacy-mark"><Layers3 size={13}/> Local context</span></footer>
      </motion.aside>}
    </AnimatePresence>

    <AnimatePresence>
      {showCanvas && <motion.section className="generation-card acrylic" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 10 }}>
        <div className="canvas-head"><div><span className="eyebrow">INTERACTIVE WORKSPACE</span><h2>{generationSpec?.title ?? "Explore an idea"}</h2></div><button className="icon-button" aria-label="Close workspace" onClick={() => setShowCanvas(false)}><X size={16}/></button></div>
        <Suspense fallback={<div className="canvas-loading">Preparing workspace…</div>}><GenerationCanvas initialSpec={generationSpec}/></Suspense>
      </motion.section>}
    </AnimatePresence>

    <motion.nav className="dock-wrap" aria-label="Neon Layer Dock" initial={false} animate={{ height: dockOpen ? 86 : 18 }} transition={{ duration: .2, ease: "easeOut" }}>
      <button className="collapse-handle" aria-label={dockOpen ? "Collapse dock" : "Expand dock"} aria-expanded={dockOpen} onClick={() => setDockOpen(value => { emit({ type: "dock.visibility", visible: !value }); return !value; })}>
        {dockOpen ? <ChevronDown size={13}/> : <ChevronUp size={13}/>}
      </button>
      <AnimatePresence initial={false}>
        {dockOpen && <motion.div className="dock acrylic" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 8 }} transition={{ duration: .16 }}>
          <button className="brand-mark" aria-label="Open Neon capabilities" onClick={() => setPanelOpen(value => !value)}><span className="brand-glyph">n</span><span className="brand-status"/></button>
          <span className="dock-divider"/>
          <button className={mode === "voice" ? "mode-button active" : "mode-button"} aria-pressed={mode === "voice"} onClick={() => selectMode("voice")}><Mic2 size={17}/><span>Voice</span></button>
          <button className={mode === "interact" ? "mode-button active" : "mode-button"} aria-pressed={mode === "interact"} onClick={() => selectMode("interact")}><Command size={17}/><span>Interact</span></button>
          <button className={mode === "conversation" ? "mode-button active" : "mode-button"} aria-pressed={mode === "conversation"} onClick={() => selectMode("conversation")}><MessageCircle size={17}/><span>Conversation</span></button>
          <span className="dock-divider utility-divider"/>
          <button className="utility-button" aria-label="Perception and context" onClick={() => selectCapability("context")}><Eye size={16}/></button>
          <button className="utility-button" aria-label="Interactive generation" onClick={() => selectCapability("generation")}><WandSparkles size={16}/></button>
          <button className="utility-button" aria-label="Learning and onboarding" onClick={() => selectCapability("learning")}><GraduationCap size={16}/></button>
          <button className="utility-button" aria-label="Settings" onClick={() => emit({ type: "surface.settings" })}><Settings2 size={16}/></button>
        </motion.div>}
      </AnimatePresence>
    </motion.nav>
  </main>;
}

export default App;
