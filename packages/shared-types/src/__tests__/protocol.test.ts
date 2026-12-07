import { describe, expect, it } from "vitest";
import type { ControlCommandName, InteractionMode, RadialTool } from "../protocol.js";

describe("shared-types protocol contracts", () => {
  it("supports all interaction modes and radial tools", () => {
    const modes: InteractionMode[] = ["Hybrid", "FabOnly", "GestureOnly"];
    const tools: RadialTool[] = [
      "Laser",
      "Spotlight",
      "Ink",
      "BlankScreen",
      "AirMouse",
      "VolumeNav",
    ];
    const cmd: ControlCommandName = "NextSlide";
    expect(modes).toHaveLength(3);
    expect(tools).toHaveLength(6);
    expect(cmd).toBe("NextSlide");
  });
});
