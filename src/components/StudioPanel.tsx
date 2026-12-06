import { useCallback, useEffect, useState } from "react";
import { Bot, Brain, Sparkles, Trash2, X } from "lucide-react";
import { invoke } from "../lib/bridge";

type Agent = {
  id: string;
  name: string;
  description: string;
  systemPrompt: string;
  model: string | null;
  skills: string;
  createdAt: number;
  updatedAt: number;
};

type Skill = {
  id: string;
  name: string;
  description: string;
  source: string;
  enabled: boolean;
};

type MemoryEntry = {
  id: string;
  scope: string;
  content: string;
  source: string;
  createdAt: number;
  updatedAt: number;
};

export type StudioTab = "agents" | "skills" | "memory";

function messageOf(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

export default function StudioPanel({
  initialTab = "agents",
  onClose,
  onUseAgent,
  activeAgentId,
}: {
  initialTab?: StudioTab;
  onClose: () => void;
  onUseAgent: (agent: Agent | null) => void;
  activeAgentId: string | null;
}) {
  const [tab, setTab] = useState<StudioTab>(initialTab);
  const [agents, setAgents] = useState<Agent[]>([]);
  const [skills, setSkills] = useState<Skill[]>([]);
  const [memories, setMemories] = useState<MemoryEntry[]>([]);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [instructions, setInstructions] = useState("");
  const [memoryScope, setMemoryScope] = useState("global");
  const [memoryText, setMemoryText] = useState("");
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    setError(null);
    try {
      if (tab === "agents") {
        const [agentRows, skillRows] = await Promise.all([
          invoke<Agent[]>("list_agents"),
          invoke<Skill[]>("list_skills"),
        ]);
        setAgents(agentRows);
        setSkills(skillRows);
      }
      if (tab === "skills") setSkills(await invoke<Skill[]>("list_skills"));
      if (tab === "memory") setMemories(await invoke<MemoryEntry[]>("list_memory", {}));
    } catch (reason) {
      setError(messageOf(reason));
    }
  }, [tab]);

  useEffect(() => {
    void reload();
  }, [reload]);

  const resetAgentForm = () => {
    setName("");
    setDescription("");
    setInstructions("");
    setSelectedSkills([]);
    setEditingId(null);
  };

  const saveAgent = async () => {
    if (!name.trim()) {
      setError("Give the agent a name.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const payload = {
        name,
        description,
        systemPrompt: instructions,
        skills: selectedSkills.join(","),
      };
      if (editingId) {
        await invoke("update_agent", { id: editingId, ...payload });
      } else {
        await invoke("create_agent", payload);
      }
      resetAgentForm();
      await reload();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(false);
    }
  };

  const editAgent = (agent: Agent) => {
    setEditingId(agent.id);
    setName(agent.name);
    setDescription(agent.description);
    setInstructions(agent.systemPrompt);
    setSelectedSkills(agent.skills.split(",").map((value) => value.trim()).filter(Boolean));
  };

  const toggleAgentSkill = (id: string) => {
    setSelectedSkills((current) =>
      current.includes(id) ? current.filter((value) => value !== id) : [...current, id],
    );
  };

  const deleteAgent = async (id: string) => {
    setBusy(true);
    try {
      await invoke("delete_agent", { id });
      if (activeAgentId === id) onUseAgent(null);
      await reload();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(false);
    }
  };

  const toggleSkill = async (skill: Skill) => {
    setBusy(true);
    try {
      await invoke("set_skill_enabled", { id: skill.id, enabled: !skill.enabled });
      await reload();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(false);
    }
  };

  const addMemory = async () => {
    if (!memoryText.trim()) return;
    setBusy(true);
    try {
      await invoke("create_memory", { scope: memoryScope.trim() || "global", content: memoryText });
      setMemoryText("");
      await reload();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(false);
    }
  };

  const exportData = async () => {
    setBusy(true);
    try {
      const snapshot = await invoke<unknown>("export_data");
      const blob = new Blob([JSON.stringify(snapshot, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = `miyori-export-${new Date().toISOString().slice(0, 10)}.json`;
      anchor.click();
      URL.revokeObjectURL(url);
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(false);
    }
  };

  const deleteMemory = async (id: string) => {
    setBusy(true);
    try {
      await invoke("delete_memory", { id });
      await reload();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop">
      <section className="studio-panel" role="dialog" aria-modal="true" aria-labelledby="studio-title">
        <header className="studio-head">
          <div>
            <span className="agent-settings-kicker">MIYORI / WORKSPACE</span>
            <h2 id="studio-title">Agents, skills and memory</h2>
          </div>
          <button className="icon-button" onClick={onClose} aria-label="Close">
            <X size={18} />
          </button>
        </header>

        <nav className="studio-tabs" aria-label="Workspace sections">
          <button className={tab === "agents" ? "active" : ""} onClick={() => setTab("agents")}>
            <Bot size={15} /> Agents
          </button>
          <button className={tab === "skills" ? "active" : ""} onClick={() => setTab("skills")}>
            <Sparkles size={15} /> Skills
          </button>
          <button className={tab === "memory" ? "active" : ""} onClick={() => setTab("memory")}>
            <Brain size={15} /> Memory
          </button>
        </nav>

        {error && <div className="companion-error" role="alert">{error}</div>}

        <div className="studio-body">
          {tab === "agents" && (
            <>
              <div className="studio-form">
                <input value={name} onChange={(event) => setName(event.target.value)} placeholder="Agent name" maxLength={80} />
                <input value={description} onChange={(event) => setDescription(event.target.value)} placeholder="Short description" />
                <textarea
                  value={instructions}
                  onChange={(event) => setInstructions(event.target.value)}
                  placeholder="Instructions this agent adds to the conversation"
                  rows={3}
                />
                <div className="studio-skill-chips" aria-label="Agent skills">
                  {skills.map((skill) => (
                    <button
                      key={skill.id}
                      type="button"
                      className={selectedSkills.includes(skill.id) ? "active" : ""}
                      onClick={() => toggleAgentSkill(skill.id)}
                    >
                      {skill.name}
                    </button>
                  ))}
                </div>
                <div className="studio-form-actions">
                  <button className="companion-primary-button" onClick={() => void saveAgent()} disabled={busy}>
                    {editingId ? "Save changes" : "Create agent"}
                  </button>
                  {editingId && (
                    <button className="companion-secondary-button" onClick={resetAgentForm} disabled={busy}>
                      Cancel
                    </button>
                  )}
                </div>
              </div>
              <div className="studio-list">
                {agents.length === 0 && <p className="provider-empty">No agents yet.</p>}
                {agents.map((agent) => (
                  <article className="studio-row" key={agent.id}>
                    <div>
                      <strong>{agent.name}</strong>
                      <span>{agent.description || "No description"}</span>
                    </div>
                    <div className="studio-row-actions">
                      <button
                        className={activeAgentId === agent.id ? "provider-use selected" : "provider-use"}
                        onClick={() => onUseAgent(activeAgentId === agent.id ? null : agent)}
                      >
                        {activeAgentId === agent.id ? "In use" : "Use"}
                      </button>
                      <button className="companion-secondary-button" onClick={() => editAgent(agent)}>
                        Edit
                      </button>
                      <button className="icon-button tiny" onClick={() => void deleteAgent(agent.id)} aria-label={`Delete ${agent.name}`}>
                        <Trash2 size={14} />
                      </button>
                    </div>
                  </article>
                ))}
              </div>
            </>
          )}

          {tab === "skills" && (
            <div className="studio-list">
              {skills.map((skill) => (
                <article className="studio-row" key={skill.id}>
                  <div>
                    <strong>{skill.name}</strong>
                    <span>{skill.description}</span>
                  </div>
                  <button
                    className={skill.enabled ? "provider-use selected" : "provider-use"}
                    onClick={() => void toggleSkill(skill)}
                    disabled={busy}
                  >
                    {skill.enabled ? "Enabled" : "Disabled"}
                  </button>
                </article>
              ))}
              {skills.length === 0 && <p className="provider-empty">No skills installed.</p>}
            </div>
          )}

          {tab === "memory" && (
            <>
              <div className="studio-form">
                <input value={memoryScope} onChange={(event) => setMemoryScope(event.target.value)} placeholder="Scope (global, companion:<id>, agent:<id>)" />
                <textarea value={memoryText} onChange={(event) => setMemoryText(event.target.value)} placeholder="Something Miyori should remember" rows={2} />
                <button className="companion-primary-button" onClick={() => void addMemory()} disabled={busy || !memoryText.trim()}>
                  Save memory
                </button>
              </div>
              <div className="studio-list">
                {memories.length === 0 && <p className="provider-empty">No memory saved yet.</p>}
                {memories.map((entry) => (
                  <article className="studio-row" key={entry.id}>
                    <div>
                      <strong>{entry.scope}</strong>
                      <span>{entry.content}</span>
                    </div>
                    <button className="icon-button tiny" onClick={() => void deleteMemory(entry.id)} aria-label="Delete memory">
                      <Trash2 size={14} />
                    </button>
                  </article>
                ))}
              </div>
            </>
          )}
        </div>

        <footer className="studio-footer">
          <span>API keys are never included in exports.</span>
          <button className="companion-secondary-button" onClick={() => void exportData()} disabled={busy}>
            Export my data
          </button>
        </footer>
      </section>
    </div>
  );
}
