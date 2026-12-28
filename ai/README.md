# Neon AI

The `ai/` component provides intelligence capabilities used by the harness:
reasoning, voice, grounding, generation and learning.

Keep these capabilities modular and replaceable. The AI component does not
own the system-wide task lifecycle or computer interaction runtime. It returns
structured results through the shared contracts in `proto/`. Planning providers receive a `PerceptionSnapshot` produced from explicitly selected targets; they should not discover or inspect desktop targets themselves.

No model provider is selected yet. Provider-specific implementations should
sit behind replaceable interfaces rather than becoming architectural dependencies.
