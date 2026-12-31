export type NeonMessage =
  | { type: "dock.mode"; mode: "voice" | "interact" | "conversation" }
  | { type: "dock.visibility"; visible: boolean }
  | { type: "surface.capability"; capability: "context" | "planning" | "execution" | "generation" | "learning" }
  | { type: "surface.settings" }
  | { type: "task.approve"; taskId: string; revision: number }
  | { type: "task.reject"; taskId: string; revision: number }
  | { type: "task.undo"; checkpointId: string }
  | { type: "task.tweak"; stepId: string }
  | { type: "canvas.variable"; name: string; value: number }
  | { type: "canvas.anchor"; anchorId: string; value: number };

declare global {
  interface Window {
    chrome?: {
      webview?: {
        postMessage: (message: unknown) => void;
        addEventListener: (name: string, cb: (event: MessageEvent) => void) => void;
        removeEventListener?: (name: string, cb: (event: MessageEvent) => void) => void;
      };
    };
  }
}

export function emit(message: NeonMessage) {
  window.chrome?.webview?.postMessage(message);
}
