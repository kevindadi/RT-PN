import { X } from "lucide-react";

export function WorkflowGuide({ onClose }: { onClose: () => void }) {
  return (
    <div className="guide-overlay" onClick={onClose}>
      <div
        className="guide-dialog wb-guide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="workflow-guide-title"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="wb-panel-heading">
          <h2 id="workflow-guide-title">Workflow guide</h2>
          <button
            className="wb-button wb-icon"
            onClick={onClose}
            aria-label="Close guide"
          >
            <X size={18} />
          </button>
        </div>
        <div className="guide-grid">
          <section className="wb-panel">
            <h2>1. Design-first scheduling (DOT / RTSL / JSON)</h2>
            <ol className="guide-steps">
              <li>
                <strong>Open or create a model.</strong> Load an RTSL DSL file, a quick-start Graphviz DOT graph, a TDG JSON file, or click New Model.
              </li>
              <li>
                <strong>Edit tasks &amp; locks.</strong> Use the Task Table, Inspector, Dependency Graph, and Resource Matrix. Execution segments (2*L + 1) and policy constraints update automatically.
              </li>
              <li>
                <strong>Verify &amp; close the loop.</strong> Run verification to inspect WCRT, slack, and deadlock traces. Click any task in Results to refine its attributes, or adopt optimal core allocations in one click.
              </li>
              <li>
                <strong>Save project (.rtpn).</strong> Persist the full SystemModel (layout, provenance, and run settings) in a .rtpn project or export to RTSL / JSON / DOT.
              </li>
            </ol>
          </section>
          <section className="wb-panel">
            <h2>2. Firmware-first timing &amp; PTPN bridge (ELF)</h2>
            <ol className="guide-steps">
              <li>
                <strong>Open ELF.</strong> Recover sections, execution roots (tasks, ISRs, callbacks), CFG blocks, RTOS lock call sites, and spawn edges via elf2tdg.
              </li>
              <li>
                <strong>Hardware &amp; WCET.</strong> Configure CPU, memory wait states, I/D caches, pipeline, multicore interference, F4/FFX flow facts, and IPET (microlp) or longest-path bounds.
              </li>
              <li>
                <strong>Task Bridge.</strong> Open Task Bridge to promote recovered roots and cycle bounds into the shared Task Model (in CPU cycles), supply periods/deadlines/priorities/lock names, and run PTPN verification.
              </li>
            </ol>
          </section>
        </div>
      </div>
    </div>
  );
}
