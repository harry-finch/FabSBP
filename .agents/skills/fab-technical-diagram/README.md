# fab-technical-diagram (draft v0.1)

An agent skill for accurate, editorial-style engineering diagrams in FabApps.

## Install manually

Copy this folder to the skills directory your agent tool uses, or include it in your project's `.agents/skills/` folder if that is the convention for that project:

```
<project>/.agents/skills/fab-technical-diagram/SKILL.md
```

In Codex, use the skill name in your request, e.g.:

```
Use $fab-technical-diagram in hero mode and generate an editable
SVG for FabSpeed based on examples/fabspeed-chip-load-hero.md.
```

Where automatic discovery varies by client, explicitly point the agent to `SKILL.md`.

## Important note on image sources

`assets/` contains two user-provided visual references for private drafting. The images have not been rights-cleared for redistribution. Exclude `assets/` from any public skill publication unless you have appropriate rights. The textual guides are written to remain useful without the pictures.

## Scope

This skill is guidance for a coding/design agent. It does not automatically add a rendering tool or image-generation capability to an agent that lacks one. Technical validation remains necessary, especially for CNC safety-relevant diagrams.
