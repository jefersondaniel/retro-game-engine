+++
title = "M.U.G.E.N-Inspired Workflows"
+++

M.U.G.E.N compatibility belongs in helpers on top of the generic framework. SFF
sprite archives, SND sound banks, AIR scripts, stage parallax DSLs, fight HUDs,
and M.U.G.E.N blend syntax should translate into framework assets, retained
renderer items, transforms, clips, and audio groups.

Use indexed images plus palette variants for P1/P2 colors. Use helper-owned
fixed-tick accumulators for deterministic fight logic. Use retained layers and
item z-order for stage/world/HUD ordering. Use audio groups and helper channel
tables for character voice ownership.

The framework does not add save-state, rollback, or fixed-tick APIs for this
workflow. Those are helper/game responsibilities.
